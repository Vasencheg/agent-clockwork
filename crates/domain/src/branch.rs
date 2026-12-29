//! The git branch that a task is worked on. A task without one has that of its parent.

use std::collections::BTreeSet;

use crate::board::{Board, MAX_DEPTH};
use crate::names::{BranchName, TaskId};
use crate::stage::Stage;
use crate::task::Task;

impl Board {
    /// Return the branch of the task, or of the nearest task above that has one.
    pub fn branch_of<'a>(&'a self, task: &'a Task) -> Option<&'a BranchName> {
        let mut current = Some(task);
        for _ in 0..MAX_DEPTH {
            let branch = &current?.branch;
            if branch.is_some() {
                return branch.as_ref();
            }
            current = self.parent_of(current?);
        }
        None
    }

    /// Return the branch the folder is on while the task is worked on. Work without a
    /// branch is done on `base`, where nothing can be committed.
    pub fn folder_branch<'a>(
        &'a self,
        task: &'a Task,
        base: &'a BranchName,
    ) -> &'a BranchName {
        self.branch_of(task).unwrap_or(base)
    }

    /// Return the work that agents have begun on the branch of `task`: itself, or what
    /// is beneath it.
    pub fn begun_on_branch_of(&self, task: &Task) -> Vec<&Task> {
        let branch = self.branch_of(task);
        let mut begun = self.descendants(&task.id);
        begun.extend(self.get(&task.id));
        begun.retain(|other| {
            self.is_leaf(&other.id)
                && other.has_had_agent()
                && self.branch_of(other) == branch
        });
        begun
    }

    /// Return whether there was work on the branch and all of it is accepted or given
    /// up.
    pub fn is_branch_finished(&self, branch: &BranchName) -> bool {
        let mut tasks =
            self.tasks().filter(|task| self.branch_of(task) == Some(branch)).peekable();
        tasks.peek().is_some() && tasks.all(|task| task.stage.is_accepted_or_dropped())
    }

    /// Return the branches with accepted work and nothing left to do on them.
    pub fn accepted_branches(&self) -> BTreeSet<&BranchName> {
        let accepted = self.tasks().filter(|task| task.stage == Stage::Closed);
        let branches: BTreeSet<_> =
            accepted.filter_map(|task| self.branch_of(task)).collect();
        branches.into_iter().filter(|branch| self.is_branch_finished(branch)).collect()
    }

    /// Return the work on a branch that is not handed over, beside the task `asking`
    /// about it. A goal is left out: what is beneath it says what is missing.
    pub fn other_unfinished_work(
        &self,
        branch: &BranchName,
        asking: &TaskId,
    ) -> Vec<&Task> {
        let is_unfinished = |task: &&Task| {
            task.id != *asking
                && !task.stage.is_terminal()
                && self.is_leaf(&task.id)
                && self.branch_of(task) == Some(branch)
        };
        self.tasks().filter(is_unfinished).collect()
    }

    /// Return the work that agents have begun and that is not handed over.
    pub fn started(&self) -> Vec<&Task> {
        self.tasks()
            .filter(|task| task.stage == Stage::InProgress && self.is_leaf(&task.id))
            .collect()
    }
}
