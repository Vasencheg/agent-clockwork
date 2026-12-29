//! All tasks of a project, by ID.
//!
//! The rules about several tasks are methods of `Board` too. They stand where their
//! subject is: in `goal.rs`, `branch.rs`, `readiness.rs`, `handoff.rs`
//! and others.

use std::collections::BTreeMap;

use crate::failure::{Failure, Remedy, Result};
use crate::names::{RoleName, TaskId};
use crate::task::Task;

/// How deep trees are walked. A chain that is longer goes round in a circle.
pub const MAX_DEPTH: usize = 64;

/// Tasks in the order of their IDs.
#[derive(Debug, Clone, Default)]
pub struct Board {
    tasks: BTreeMap<TaskId, Task>,
}

impl Board {
    /// Return a board with these tasks.
    pub fn new(tasks: Vec<Task>) -> Board {
        Board { tasks: tasks.into_iter().map(|task| (task.id.clone(), task)).collect() }
    }

    /// Return the task with that ID.
    pub fn get(&self, id: &TaskId) -> Option<&Task> {
        self.tasks.get(id)
    }

    /// Return the task with that ID, or the refusal for one that is not here.
    pub fn find(&self, id: &TaskId) -> Result<&Task> {
        self.get(id).ok_or_else(|| {
            Failure::new(format!("There is no task {id} on this board."))
                .with(Remedy::ListTasks)
        })
    }

    /// Return the task above, if it is on this board.
    pub fn parent_of(&self, task: &Task) -> Option<&Task> {
        task.parent.as_ref().and_then(|parent| self.get(parent))
    }

    /// Return all tasks.
    pub fn tasks(&self) -> impl Iterator<Item = &Task> {
        self.tasks.values()
    }

    /// Return a board with only the tasks that `keep` says yes to.
    pub fn filtered(&self, keep: impl Fn(&Task) -> bool) -> Board {
        Board::new(self.tasks().filter(|task| keep(task)).cloned().collect())
    }

    /// Return the roles with tasks that are not accepted or dropped yet, and these tasks.
    pub fn roles_in_use(&self) -> BTreeMap<RoleName, Vec<TaskId>> {
        let mut roles: BTreeMap<RoleName, Vec<TaskId>> = BTreeMap::new();
        for task in self.tasks().filter(|task| !task.stage.is_accepted_or_dropped()) {
            roles.entry(task.role.clone()).or_default().push(task.id.clone());
        }
        roles
    }

    /// Return how many tasks there are.
    pub fn len(&self) -> usize {
        self.tasks.len()
    }

    /// Return whether there is no task.
    pub fn is_empty(&self) -> bool {
        self.tasks.is_empty()
    }
}
