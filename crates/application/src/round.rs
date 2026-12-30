//! One round of the motor: one pass over the board.
//!
//! In this order: agents without a terminal are ended, tasks whose agent is gone are put
//! back, agents of stopped tasks and waiting planners are told, the room hears its news,
//! planners that ended are started again, folders that no task needs are removed, and
//! ready tasks are started. When rounds run is decided in `motor.rs`.

use std::collections::BTreeMap;
use std::path::Path;

use cwk_adapters::settings::Settings;
use cwk_adapters::store;
use cwk_domain::actor::Actor;
use cwk_domain::call::Call;
use cwk_domain::change::Change;
use cwk_domain::event::Event;
use cwk_domain::failure::{Failure, Remedy, Result, fail};
use cwk_domain::names::TaskId;
use cwk_domain::resource::as_list;
use cwk_domain::stage::Stage;
use cwk_domain::start_plan::{ResourceWait, StartPlan};
use cwk_domain::worktree::{are_freed_by_person, no_folder_text};
use cwk_operations::recovery;

use crate::actions::Actions;
use crate::agent_updates::AgentUpdates;
use crate::branch_cleaner::BranchCleaner;
use crate::machine::Machine;
use crate::orphaned_agents;
use crate::planner_restarter::PlannerRestarter;
use crate::room_keeper::RoomKeeper;
use crate::session_hook::InstructionWriter;
use crate::start_queue::QueuePreview;
use crate::task_starter::TaskStarter;

/// What became of each task that was tried, in that order.
pub type TaskOutcomes = Vec<(TaskId, Result<Change>)>;

/// What one round did.
#[derive(Debug, Default, PartialEq)]
pub struct RoundReport {
    /// Tasks whose agent was gone: put back in the queue, or stopped.
    pub freed: TaskOutcomes,
    /// Agents without a terminal that could not be ended, and why. They may still
    /// change files.
    pub still_running: BTreeMap<String, Failure>,
    /// Tasks that were started, or whose planner was told or brought back.
    pub started: TaskOutcomes,
    /// Agents that heard now what changed while they were busy, or why not.
    pub news: Vec<Event>,
    /// Folders and branches whose work is over: removed, or why not.
    pub cleared: Vec<Event>,
    /// The calls that were told.
    pub announced: Vec<Call>,
    /// What else went wrong.
    pub failures: Vec<Failure>,
    /// Why parts of the round were left out. The other parts were done.
    pub failed_steps: Vec<Failure>,
    /// Whether the round came as far as to start tasks.
    pub has_tried_starts: bool,
}

impl RoundReport {
    /// Return whether nothing happened that the person may want to know.
    pub fn is_empty(&self) -> bool {
        let RoundReport { freed, started, news, cleared, announced, .. } = self;
        freed.is_empty()
            && self.still_running.is_empty()
            && started.is_empty()
            && news.is_empty()
            && cleared.is_empty()
            && announced.is_empty()
            && self.failures.is_empty()
            && self.failed_steps.is_empty()
    }

    /// Return whether something that was tried did not succeed.
    pub fn has_failure(&self) -> bool {
        let is_failure = |event: &Event| {
            matches!(event, Event::AgentNotTold { .. } | Event::FolderNotRemoved { .. })
        };
        !(self.failures.is_empty()
            && self.failed_steps.is_empty()
            && self.still_running.is_empty())
            || self.news.iter().chain(&self.cleared).any(is_failure)
            || self
                .freed
                .iter()
                .chain(&self.started)
                .any(|(_, outcome)| outcome.is_err())
    }

    /// Return what a step gave, or nothing if it failed. Why is kept in the report.
    pub fn result_of<T: Default>(&mut self, step: Result<T>) -> T {
        step.unwrap_or_else(|failure| {
            self.failed_steps.push(failure);
            T::default()
        })
    }

    /// Return why tasks could not be started, or their agents not told.
    pub fn failed_starts(&self) -> BTreeMap<TaskId, Failure> {
        let mut failed = BTreeMap::new();
        for event in &self.news {
            if let Event::AgentNotTold { task, because, remedy } = event {
                let (because, remedy) = (because.clone(), remedy.clone());
                failed.insert(task.clone(), Failure { because, remedy });
            }
        }
        for (task, outcome) in &self.started {
            if let Err(failure) = outcome {
                failed.insert(task.clone(), failure.clone());
            }
        }
        failed
    }
}

/// Return what was not done after these changes were saved.
fn failed_follow_ups(outcomes: &TaskOutcomes) -> Vec<Failure> {
    let changes = outcomes.iter().filter_map(|(_, outcome)| outcome.as_ref().ok());
    let failure = |event: &Event| match event {
        Event::FollowUpFailed { because, remedy } => {
            Some(Failure { because: because.clone(), remedy: remedy.clone() })
        }
        _ => None,
    };
    changes.flat_map(|change| &change.events).filter_map(failure).collect()
}

/// Runs rounds on one board for the person or agent that started the motor.
pub struct Round<'a> {
    pub root: &'a Path,
    pub actor: &'a Actor,
    pub writer: &'a dyn InstructionWriter,
}

impl Round<'_> {
    /// Run one round with that many slots. If a step fails, the others are done all the
    /// same: what one folder does to git must not keep the person from hearing.
    pub fn run(&self, slots: u64) -> Result<RoundReport> {
        let Round { root, actor, writer } = *self;
        let settings = Settings::read(root)?;
        let mut report = RoundReport {
            still_running: orphaned_agents::end_all(root, settings.host),
            ..RoundReport::default()
        };
        let freed = self.requeue_lost(&settings, &report.still_running);
        report.freed = report.result_of(freed);
        report.failed_steps.extend(failed_follow_ups(&report.freed));
        let board = store::board(root)?;
        let updates =
            AgentUpdates { root, settings: &settings, board: &board, caller: None };
        report.news = report.result_of(updates.tell_stopped_agents());
        let planner_news = report.result_of(updates.tell_waiting_planners());
        report.news.extend(planner_news);
        let keeper = RoomKeeper { root, writer };
        report.started = report.result_of(updates.bring_news_to_room(&keeper));
        let restarter = PlannerRestarter { root, actor, settings: &settings, writer };
        let planners = report.result_of(restarter.restart_gone());
        report.freed.extend(planners.stopped);
        report.started.extend(planners.started);
        let board = store::board(root)?;
        let cleaner = BranchCleaner { root, settings: &settings, board: &board };
        report.cleared = report.result_of(cleaner.remove_finished());
        let machine = Machine { root };
        match machine.lock() {
            Ok(_lock) => {
                let outcomes = self.start_queue(&machine, slots);
                report.has_tried_starts = outcomes.is_ok();
                let started = report.result_of(outcomes);
                report.started.extend(started);
            }
            // The tasks are started in a later round. If that is refused again and
            // again, the person has to hear why nothing starts.
            Err(failure) => report.failed_steps.push(failure),
        }
        Ok(report)
    }

    /// Put the tasks back in the queue whose agent is gone. Where the host does not
    /// answer, the agent may still be there, so nothing is done. The same goes for one
    /// that could not be ended.
    fn requeue_lost(
        &self,
        settings: &Settings,
        still_running: &BTreeMap<String, Failure>,
    ) -> Result<TaskOutcomes> {
        let Round { root, .. } = *self;
        let host = settings.host;
        let board = store::board(root)?;
        let mut outcomes = TaskOutcomes::new();
        for task in board.tasks() {
            // A stopped task waits for a person and needs no agent.
            if task.stage != Stage::InProgress
                || task.stopped_by.is_some()
                || !board.is_leaf(&task.id)
            {
                continue;
            }
            let agent = task.id.to_string();
            let status = host.status_of(&agent, root);
            if !status.is_gone() || still_running.contains_key(&agent) {
                continue;
            }
            let outcome = self.actions().perform(|situation| {
                recovery::requeue_after_loss(&task.id, &status, situation)
            });
            outcomes.push((task.id.clone(), outcome));
        }
        Ok(outcomes)
    }

    /// Write down what this board holds, and start what has room.
    fn start_queue(&self, machine: &Machine, slots: u64) -> Result<TaskOutcomes> {
        let queue = QueuePreview::read(self.root, slots)?;
        machine.replace_claims(queue.claims)?;
        self.start_ready(&queue.plan)
    }

    /// Start what the plan says. Each start is saved by itself: an agent that runs is
    /// not taken back because a later one failed.
    fn start_ready(&self, plan: &StartPlan) -> Result<TaskOutcomes> {
        let Round { root, actor, writer } = *self;
        // The person hears of these as of any task that could not be started.
        let mut outcomes = waits_for_person(plan);
        let starter = TaskStarter { root, actor };
        for id in &plan.starting {
            let started = starter.start_on_locked_machine(id, writer);
            outcomes.push((id.clone(), started));
        }
        Ok(outcomes)
    }

    fn actions(&self) -> Actions {
        Actions {
            root: self.root.to_path_buf(),
            actor: self.actor.clone(),
            typed_at: None,
        }
    }
}

/// Return the tasks that wait for something that only the person can free, and why.
fn waits_for_person(plan: &StartPlan) -> TaskOutcomes {
    let mut waits = TaskOutcomes::new();
    for wait in plan.resource_waits.iter().filter(|wait| wait.needs_person()) {
        waits.push((wait.task.clone(), Err(why_it_waits(wait))));
    }
    for wait in &plan.worktree_waits {
        if are_freed_by_person(&wait.occupied) {
            waits.push((wait.task.clone(), fail(no_folder_text(&wait.occupied))));
        }
    }
    waits.extend(plan.role_faults.iter().cloned().map(|(id, fault)| (id, Err(fault))));
    waits
}

fn why_it_waits(wait: &ResourceWait) -> Failure {
    let name = wait.resource.clone();
    if wait.is_undeclared {
        let because = format!("it takes {name}, which is not declared any more.");
        return Failure::new(because).with(Remedy::DeclareResource(name));
    }
    let because = format!("it takes {name}, held by {}.", as_list(&wait.held_by));
    Failure::new(because).with(Remedy::ReleaseResource(name))
}
