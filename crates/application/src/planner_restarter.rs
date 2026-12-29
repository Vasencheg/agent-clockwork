//! Start a planner again when it is needed and its agent has ended.
//!
//! A goal stays in progress while the tasks beneath it are done, and its planner may be
//! gone by then. It comes back only when there is something for it to act on.

use std::path::Path;

use cwk_adapters::journal::{self, Journal};
use cwk_adapters::role_setups::RoleSetups;
use cwk_adapters::settings::Settings;
use cwk_adapters::store::Store;
use cwk_adapters::{delivery_log, prompts, roles, room_file, worktrees};
use cwk_domain::actor::Actor;
use cwk_domain::agent_status::AgentStatus;
use cwk_domain::board::Board;
use cwk_domain::call::calls_for_planner;
use cwk_domain::change::Change;
use cwk_domain::failure::Result;
use cwk_domain::names::TaskId;
use cwk_domain::prompt::render;
use cwk_domain::stage::Stage;
use cwk_domain::task::Task;
use cwk_operations::{Situation, recovery};

use crate::agent_launcher::AgentLauncher;
use crate::agent_monitor::live_agents;
use crate::agent_updates::changes_text;
use crate::bookkeeping;
use crate::folder_allocator::FolderAllocator;
use crate::folders::Folders;
use crate::resources::with_shared;
use crate::round::TaskOutcomes;
use crate::session_hook::InstructionWriter;

/// Brings planners back to the goals of one board.
pub struct PlannerRestarter<'a> {
    pub root: &'a Path,
    pub actor: &'a Actor,
    pub settings: &'a Settings,
    pub writer: &'a dyn InstructionWriter,
}

/// The goals whose planner was needed and gone.
#[derive(Default)]
pub struct RestartedPlanners {
    /// Those that were stopped, because their planner was lost too often.
    pub stopped: TaskOutcomes,
    pub started: TaskOutcomes,
}

impl PlannerRestarter<'_> {
    /// Start the planners that are gone and have something to act on.
    pub fn restart_gone(&self) -> Result<RestartedPlanners> {
        let store = Store::read(self.root)?;
        let board = &store.board;
        let mut restarted = RestartedPlanners::default();
        let gone = self.goals_without_planner(board)?;
        if gone.is_empty() {
            return Ok(restarted);
        }
        let agents = live_agents(board, &|name| self.status_of(name));
        for (goal, status) in gone {
            let has_news = !self.news_of(&goal.id)?.is_empty();
            let calls = calls_for_planner(&goal.id, board, &agents);
            if !has_news && delivery_log::told_calls(self.root).knows_all(&calls) {
                continue;
            }
            let outcome = self.restart(&goal.id, &status);
            let is_stopped = outcome.as_ref().is_ok_and(|change| {
                change.tasks.iter().any(|task| task.stopped_by.is_some())
            });
            let outcomes = if is_stopped {
                &mut restarted.stopped
            } else {
                &mut restarted.started
            };
            outcomes.push((goal.id.clone(), outcome));
        }
        Ok(restarted)
    }

    /// Return the goals in progress whose planner has ended, and how. Those of the role
    /// in the room are planned there.
    fn goals_without_planner<'a>(
        &self,
        board: &'a Board,
    ) -> Result<Vec<(&'a Task, AgentStatus)>> {
        let room = room_file::read(self.root)?;
        let mut goals = Vec::new();
        for task in board.tasks() {
            if task.stage != Stage::InProgress
                || !task.can_continue()
                || board.is_leaf(&task.id)
                || room.as_ref().is_some_and(|room| room.role == task.role)
            {
                continue;
            }
            let status = self.status_of(&task.id.to_string());
            let is_gone = match status {
                AgentStatus::Exited { .. } => true,
                // It ran, and the host has forgotten it.
                AgentStatus::NotStarted => task.has_had_agent(),
                AgentStatus::Starting
                | AgentStatus::Working { .. }
                | AgentStatus::Idle { .. }
                | AgentStatus::Blocked { .. }
                | AgentStatus::Faulted { .. }
                | AgentStatus::Unreported { .. }
                | AgentStatus::Untracked { .. }
                | AgentStatus::Unreachable { .. } => false,
            };
            if is_gone {
                goals.push((task, status));
            }
        }
        Ok(goals)
    }

    /// Record that the planner is gone, and start another one unless that happened too
    /// often.
    fn restart(&self, id: &TaskId, status: &AgentStatus) -> Result<Change> {
        let decide = || self.decide(id, status);
        let (store, change) = decide()?;
        let board = store.board.clone();
        let goal = change.tasks.first().cloned().unwrap_or(board.find(id)?.clone());
        if goal.stopped_by.is_some() {
            store.save(&change)?;
            bookkeeping::write_down(self.root, &change.events, None)?;
            return Ok(change);
        }
        let update = self.update_text(&goal)?;
        let instructions = self.writer.for_task(id)?;
        let project = worktrees::project_of(self.root)?;
        let _lock = project.lock()?;
        let launcher = AgentLauncher {
            root: self.root,
            settings: self.settings,
            setups: &RoleSetups::read(self.root)?,
            roles: &roles::read(self.root)?,
        };
        let allocator = FolderAllocator {
            root: self.root,
            settings: self.settings,
            board: &board,
            folders: &Folders::find(project)?,
        };
        let update = Some(&*update);
        let decided = (store, change);
        launcher
            .launch(&goal, decided, &allocator, &instructions, update, decide)
            .map_err(|failed| failed.failure)
    }

    /// Read the board and decide. Nothing is saved.
    fn decide(&self, id: &TaskId, status: &AgentStatus) -> Result<(Store, Change)> {
        let store = Store::read(self.root)?;
        let change = recovery::record_planner_loss(
            id,
            status,
            &Situation {
                actor: self.actor,
                board: &store.board,
                roles: &roles::read(self.root)?,
                proposals: &store.proposals,
                resources: &with_shared(store.resources.clone())?,
            },
        )?;
        Ok((store, change))
    }

    /// Return what the planner is told: that it comes back, and what is new.
    fn update_text(&self, goal: &Task) -> Result<String> {
        let news = self.news_of(&goal.id)?;
        let id = goal.id.to_string();
        let changed =
            if news.is_empty() { String::new() } else { changes_text(goal, &news) };
        let values = [("TASK", &*id), ("CHANGED", &*changed)];
        render(prompts::PLANNER_RESTARTED, &prompts::read(self.root)?, &values)
    }

    fn news_of(&self, id: &TaskId) -> Result<Vec<journal::News>> {
        Ok(Journal::read(self.root)?.untold_news(id, Some(&id.to_string())))
    }

    fn status_of(&self, agent: &str) -> AgentStatus {
        self.settings.host.status_of(agent, self.root)
    }
}
