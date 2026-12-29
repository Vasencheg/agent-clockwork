//! Which paused tasks still need their folder, and so keep their slot.
//!
//! A task is paused while it is stopped or waits for an answer. Another may have the
//! folder as soon as the agent ended its turn and its work is committed.

use std::collections::BTreeSet;

use crate::agent_status::AgentStatuses;
use crate::board::Board;
use crate::names::{BranchName, TaskId};
use crate::stage::Stage;
use crate::task::Task;

/// A folder that is worked in: its branch, and the files that are not committed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderState {
    pub branch: Option<BranchName>,
    /// The branch of work that has none of its own.
    pub base: BranchName,
    pub changed: Vec<String>,
}

/// Why a paused task keeps its slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HoldReason {
    /// Its agent has not ended the turn, so it can still change files.
    AgentBusy,
    /// Files are not committed, and they can be those of the task.
    UncommittedFiles(Vec<String>),
    /// Git fails in its folder.
    UnreadableFolder,
}

/// A paused task that keeps its slot, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PausedTask {
    pub task: TaskId,
    pub reason: HoldReason,
}

impl Board {
    /// Return the tasks in work that are paused.
    pub fn paused(&self) -> Vec<&Task> {
        let mut paused = self.started();
        paused.retain(|task| !task.can_continue());
        paused
    }

    /// Return the paused tasks that keep their slot, and why. `folder_of` gives the
    /// state of the folder of a task, or `None` where git cannot read it.
    ///
    /// Resources are not given up: a bench may be in the middle of a measurement.
    pub fn tasks_keeping_slots(
        &self,
        agents: &AgentStatuses,
        folder_of: impl Fn(&Task) -> Option<FolderState>,
    ) -> Vec<PausedTask> {
        let mut keeping = Vec::new();
        for task in self.paused() {
            let agent = agents.get(&task.id);
            let has_ended_turn =
                agent.is_some_and(|agent| agent.is_idle() || agent.is_gone());
            let reason = match folder_of(task) {
                None => HoldReason::UnreadableFolder,
                Some(_) if !has_ended_turn => HoldReason::AgentBusy,
                Some(folder) => match self.uncommitted_files(task, &folder) {
                    [] => continue,
                    files => HoldReason::UncommittedFiles(files.to_vec()),
                },
            };
            keeping.push(PausedTask { task: task.id.clone(), reason });
        }
        keeping
    }

    /// Return the paused tasks that gave up their slot: all but those that keep it.
    pub fn released_tasks(&self, keeping: &[PausedTask]) -> BTreeSet<TaskId> {
        let paused = self.paused().into_iter().map(|task| &task.id);
        paused
            .filter(|id| keeping.iter().all(|task| task.task != **id))
            .cloned()
            .collect()
    }

    /// Return whether an agent began the task and it waits to be started again.
    pub fn is_left_unfinished(&self, task: &Task) -> bool {
        task.stage == Stage::New && self.is_leaf(&task.id) && task.has_had_agent()
    }

    /// Return the files that are not committed, if they can be those of a paused task.
    /// They are not where the folder is on another branch, or where another task works.
    pub fn uncommitted_files<'a>(
        &self,
        task: &Task,
        folder: &'a FolderState,
    ) -> &'a [String] {
        let branch = self.folder_branch(task, &folder.base);
        let is_shared = self.started().iter().any(|other| {
            other.can_continue() && self.folder_branch(other, &folder.base) == branch
        });
        if folder.branch.as_ref() == Some(branch) && !is_shared {
            &folder.changed
        } else {
            &[]
        }
    }

    /// Return the tasks in work that need the folder on another branch.
    pub fn working_away_from(
        &self,
        folder: &FolderState,
        released: &BTreeSet<TaskId>,
    ) -> Vec<&Task> {
        let mut misplaced = self.started();
        misplaced.retain(|task| {
            !released.contains(&task.id)
                && Some(self.folder_branch(task, &folder.base))
                    != folder.branch.as_ref()
        });
        misplaced
    }
}
