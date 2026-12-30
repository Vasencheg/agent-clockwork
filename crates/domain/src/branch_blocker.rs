//! What keeps a task that is ready from starting because of a branch.
//!
//! The task has no branch, or it needs files from one that is not merged, or a branch
//! has another name in git than on the board, or git cannot say.
//! Whether git has the work is asked in the `application` crate.

use std::collections::BTreeSet;

use crate::board::Board;
use crate::contract::{Contract, ContractRef};
use crate::failure::{Failure, Remedy};
use crate::names::{BranchName, TaskId};
use crate::task::Task;

/// Why a task cannot start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchBlocker {
    /// No branch is named, or only the main one. `goal` is where to name it.
    Missing { goal: TaskId },
    /// `branch` has files that the task needs, and `into` has to get them.
    Unmerged {
        source: ContractRef,
        branch: BranchName,
        into: BranchName,
        /// Work goes on that may still bring the merge.
        is_under_way: bool,
    },
    /// The branch `old` is called `new` in git, and the board does not know it.
    Renamed {
        old: BranchName,
        new: BranchName,
        /// Where the board has the old name.
        goal: TaskId,
        /// Whether that can still be changed: not after the work was handed over.
        can_be_named: bool,
    },
    /// Git could not say how the branch stands.
    Unknown { because: String },
}

impl BranchBlocker {
    /// Return whether nothing on the board leads out of it.
    pub fn needs_decision(&self) -> bool {
        match self {
            BranchBlocker::Missing { .. }
            | BranchBlocker::Renamed { .. }
            | BranchBlocker::Unknown { .. } => true,
            BranchBlocker::Unmerged { is_under_way, .. } => !is_under_way,
        }
    }

    /// Return why the task does not start, and what can be done.
    pub fn as_failure(&self) -> Failure {
        match self {
            BranchBlocker::Missing { goal } => {
                Failure::new("it has no branch to work on.")
                    .with(Remedy::NameBranch(goal.clone()))
            }
            // Who merges is decided by the project.
            BranchBlocker::Unmerged { source, branch, into, .. } => {
                Failure::new(format!(
                    "it needs {source}, which is in {branch} and not in {into}. It can \
                     start after {branch} is merged into {into}, or deleted if that was \
                     done as one commit."
                ))
            }
            BranchBlocker::Unknown { because } => Failure::new(because),
            BranchBlocker::Renamed { old, new, goal, can_be_named } => {
                let because = format!(
                    "{old} is called {new} in git now, and the board has the old name."
                );
                if *can_be_named {
                    Failure::new(because).with(Remedy::NameBranch(goal.clone()))
                } else {
                    Failure::new(format!("{because} Rename it back to {old} in git."))
                }
            }
        }
    }

    /// Return what the task waits for, in a few words.
    pub fn as_text(&self) -> String {
        match self {
            BranchBlocker::Missing { goal } => {
                format!("waits for the name of a branch on {goal}")
            }
            BranchBlocker::Unmerged { branch, into, .. } => {
                format!("waits for {branch} in {into}")
            }
            BranchBlocker::Unknown { because } => {
                format!("waits, because git failed: {because}")
            }
            BranchBlocker::Renamed { old, new, .. } => {
                format!("waits: {old} is called {new} in git")
            }
        }
    }
}

/// Files that a task needs from another branch, and the commit they are in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequiredFiles {
    pub source: ContractRef,
    pub branch: BranchName,
    /// Where that branch is named.
    pub goal: TaskId,
    /// The last checkpoint of the task that made them.
    pub commit: String,
}

impl Board {
    /// Return where to name a branch for `task`: where it is named now, or the top.
    pub fn goal_to_name<'a>(&'a self, task: &'a Task) -> &'a TaskId {
        if task.branch.is_some() {
            return &task.id;
        }
        let above = self.ancestors(&task.id);
        match above.iter().find(|goal| goal.branch.is_some()) {
            Some(goal) => &goal.id,
            None => &self.top_of(task).id,
        }
    }

    /// Return the files handed over to `task` that were made on another branch.
    ///
    /// Those it was begun with are left out: it had them then. So are those of a task
    /// without a checkpoint: no merge can bring them.
    pub fn files_from_other_branches(&self, task: &Task) -> Vec<RequiredFiles> {
        let own = self.branch_of(task);
        let mut needed = Vec::new();
        for source in &task.requires {
            let Some(producer) = self.get(&source.task) else {
                continue;
            };
            let Some(promise) = producer.promise(&source.name) else {
                continue;
            };
            let was_given_at_start = task.built_on.iter().any(|used| {
                used.source == *source
                    && Some(&used.delivery) == promise.delivery.as_ref()
                    && used.is_of_round(producer.sent_back)
            });
            if was_given_at_start || !promise.kind.names_path() {
                continue;
            }
            let source_task = self.producer_beneath(producer, promise);
            let branch = self.branch_of(source_task);
            if let (Some(branch), Some(step)) = (branch, source_task.steps.last())
                && Some(branch) != own
            {
                needed.push(RequiredFiles {
                    source: source.clone(),
                    branch: branch.clone(),
                    goal: self.goal_to_name(source_task).clone(),
                    commit: step.commit.clone(),
                });
            }
        }
        needed
    }

    /// Return who made what a goal hands over: itself, or a task beneath it.
    fn producer_beneath<'a>(
        &'a self,
        producer: &'a Task,
        promise: &Contract,
    ) -> &'a Task {
        let mut source_task = producer;
        while source_task.steps.is_empty() && !self.is_leaf(&source_task.id) {
            let beneath = source_task
                .built_on
                .iter()
                .filter(|used| used.source.name == promise.name)
                .find_map(|used| self.get(&used.source.task));
            match beneath {
                Some(task) => source_task = task,
                None => break,
            }
        }
        source_task
    }

    /// Return whether work on `branch` can go on although `waiting` tasks do not.
    pub fn can_branch_go_on(
        &self,
        branch: &BranchName,
        waiting: &BTreeSet<TaskId>,
    ) -> bool {
        let held_up = self.held_up_by(waiting);
        self.tasks().any(|task| {
            // Finished work beneath a goal that is held up is accepted only with the
            // goal.
            let waits_for_goal = task.stage.is_terminal()
                && self
                    .ancestors(&task.id)
                    .iter()
                    .any(|goal| held_up.contains(&goal.id));
            self.branch_of(task) == Some(branch)
                && !held_up.contains(&task.id)
                && !task.stage.is_accepted_or_dropped()
                && !waits_for_goal
        })
    }

    /// Return the tasks that cannot be finished before the `waiting` ones are.
    fn held_up_by(&self, waiting: &BTreeSet<TaskId>) -> BTreeSet<TaskId> {
        let mut held_up = waiting.clone();
        loop {
            let is_blocked = |task: &&Task| {
                !held_up.contains(&task.id)
                    && !task.stage.is_terminal()
                    && (task
                        .requires
                        .iter()
                        .any(|needed| held_up.contains(&needed.task))
                        || self
                            .children(&task.id)
                            .iter()
                            .any(|child| held_up.contains(&child.id)))
            };
            let blocked: Vec<TaskId> =
                self.tasks().filter(is_blocked).map(|task| task.id.clone()).collect();
            if blocked.is_empty() {
                return held_up;
            }
            held_up.extend(blocked);
        }
    }
}
