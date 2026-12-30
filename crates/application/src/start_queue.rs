//! What a motor would start now, and what is next in line.
//!
//! The rules are in `domain/src/start_plan.rs`. What they judge by is read here: the
//! tasks, the agents that run, the folders, the resources and the settings.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use cwk_adapters::role_setups::RoleSetups;
use cwk_adapters::settings::Settings;
use cwk_adapters::{room_file, store, worktrees};
use cwk_domain::agent_status::AgentStatuses;
use cwk_domain::board::Board;
use cwk_domain::branch_blocker::BranchBlocker;
use cwk_domain::failure::Result;
use cwk_domain::names::TaskId;
use cwk_domain::pause::PausedTask;
use cwk_domain::resource::Claim;
use cwk_domain::start_plan::{StartConditions, StartPlan};
use cwk_domain::task::Task;

use crate::agent_monitor::{live_agents, waiting_for_news};
use crate::branch_checker::BranchChecker;
use crate::folders::Folders;
use crate::library::Library;
use crate::machine::Machine;
use crate::resources::with_shared;

/// The queue of one board, as everything around it is now.
pub struct StartQueue<'a> {
    pub root: &'a Path,
    pub settings: &'a Settings,
    pub board: &'a Board,
    pub agents: &'a AgentStatuses,
    pub folders: &'a Folders,
    pub blockers: &'a BTreeMap<TaskId, BranchBlocker>,
}

impl StartQueue<'_> {
    /// Return what a motor with that many slots starts now. `paused` are the tasks that
    /// keep their slot while they wait.
    pub fn plan(&self, slots: u64, paused: &[PausedTask]) -> Result<StartPlan> {
        let StartQueue { root, settings, board, .. } = *self;
        let has_folder_for_each = settings.has_folder_for_each_branch;
        let status_of =
            |task: &Task| settings.host.status_of(&task.id.to_string(), root);
        let worktree_pool = if has_folder_for_each {
            let max_folders = settings.max_folders()?;
            Some(self.folders.pool(board, settings.base()?, max_folders, status_of))
        } else {
            None
        };
        let mut resuming = waiting_for_news(root, board, settings.host)?;
        resuming.extend(self.left_in_folder()?);
        Ok(StartPlan::new(StartConditions {
            board: &board.with_live_tasks(self.agents),
            declared: &with_shared(store::resources(root)?)?,
            slots,
            external_usage: &Machine { root }.external_usage()?,
            worktree_pool,
            resuming,
            in_room: planned_in_room(root, board)?,
            released: board.released_tasks(paused),
            blockers: self.blockers,
            role_faults: Library { root }.faults_of(board.roles_in_use().keys()),
        }))
    }

    /// Return what the tasks here hold on the machine now.
    fn claims(&self, paused: &[PausedTask]) -> Result<Vec<Claim>> {
        let StartQueue { root, settings, board, agents, .. } = *self;
        let returning = waiting_for_news(root, board, settings.host)?;
        let released = board.released_tasks(paused);
        Ok(board.with_live_tasks(agents).claims(&released, &returning))
    }

    /// Return the tasks to start again whose files are in the folder uncommitted. It is
    /// not switched to another branch until they are committed.
    fn left_in_folder(&self) -> Result<BTreeSet<TaskId>> {
        let base = self.settings.base()?;
        let has_folder_for_each = self.settings.has_folder_for_each_branch;
        let mut unfinished = BTreeSet::new();
        for task in
            self.board.tasks().filter(|task| self.board.is_left_unfinished(task))
        {
            let folder =
                self.folders.state_for(task, self.board, base, has_folder_for_each);
            if let Some(folder) = folder
                && !self.board.uncommitted_files(task, &folder).is_empty()
            {
                unfinished.insert(task.id.clone());
            }
        }
        Ok(unfinished)
    }
}

/// Return the new tasks that the agent in the room has yet to plan.
fn planned_in_room(root: &Path, board: &Board) -> Result<BTreeSet<TaskId>> {
    let Some(room) = room_file::read(root)? else {
        return Ok(BTreeSet::new());
    };
    let planned =
        board.tasks().filter(|task| board.is_planned_in_room(task, &room.role));
    Ok(planned.map(|task| task.id.clone()).collect())
}

/// Return the paused tasks that keep their slot, and why.
pub fn tasks_keeping_slots(
    board: &Board,
    agents: &AgentStatuses,
    folders: &Folders,
    settings: &Settings,
) -> Result<Vec<PausedTask>> {
    let base = settings.base()?;
    let has_folder_for_each = settings.has_folder_for_each_branch;
    Ok(board.tasks_keeping_slots(agents, |task| {
        folders.state_for(task, board, base, has_folder_for_each)
    }))
}

/// The queue of a board as it is now: what `cwk motor next` shows, and what a round of
/// the motor starts.
pub struct QueuePreview {
    pub plan: StartPlan,
    pub board: Board,
    pub paused: Vec<PausedTask>,
    /// What the tasks here hold on the machine.
    pub claims: Vec<Claim>,
}

impl QueuePreview {
    /// Return what a motor with that many slots would start on the board.
    pub fn read(root: &Path, slots: u64) -> Result<QueuePreview> {
        let board = store::board(root)?;
        let settings = Settings::read(root)?;
        // No agent starts while the settings say wrongly which one it is.
        RoleSetups::read(root)?;
        let status_of = |name: &str| settings.host.status_of(name, root);
        let agents = live_agents(&board, &status_of);
        let folders = Folders::find(worktrees::project_of(root)?)?;
        let blockers =
            BranchChecker { project: &folders.project, base: settings.base()? }
                .blockers(&board)?;
        let paused = tasks_keeping_slots(&board, &agents, &folders, &settings)?;
        let queue = StartQueue {
            root,
            settings: &settings,
            board: &board,
            agents: &agents,
            folders: &folders,
            blockers: &blockers,
        };
        let (plan, claims) = (queue.plan(slots, &paused)?, queue.claims(&paused)?);
        Ok(QueuePreview { plan, paused, claims, board })
    }
}
