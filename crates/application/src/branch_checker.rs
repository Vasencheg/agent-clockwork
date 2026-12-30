//! Ask git whether a task has a branch, and the files on it that it needs. What the
//! answer means for a task is decided in `domain/src/branch_blocker.rs`.

use std::collections::{BTreeMap, BTreeSet};

use cwk_adapters::git::Checkout;
use cwk_domain::board::Board;
use cwk_domain::branch_blocker::BranchBlocker;
use cwk_domain::failure::Result;
use cwk_domain::names::{BranchName, TaskId};
use cwk_domain::readiness::Readiness;
use cwk_domain::stage::Stage;
use cwk_domain::task::Task;

/// Says which tasks could start if it were not for their branch.
pub struct BranchChecker<'a> {
    pub project: &'a Checkout,
    /// The branch that work starts from and is merged into.
    pub base: &'a BranchName,
}

impl BranchChecker<'_> {
    /// Return what keeps each such task from starting. A fault of git holds only the task
    /// that it was asked about.
    pub fn blockers(&self, board: &Board) -> BTreeMap<TaskId, BranchBlocker> {
        let mut blockers = BTreeMap::new();
        for task in board.tasks() {
            let blocker = self.blocker_of(task, board).unwrap_or_else(|failure| {
                Some(BranchBlocker::Unknown { because: failure.because })
            });
            if let Some(blocker) = blocker {
                blockers.insert(task.id.clone(), blocker);
            }
        }
        let waiting: BTreeSet<TaskId> = blockers.keys().cloned().collect();
        for blocker in blockers.values_mut() {
            if let BranchBlocker::Unmerged { branch, is_under_way, .. } = blocker {
                *is_under_way =
                    branch != self.base && board.can_branch_go_on(branch, &waiting);
            }
        }
        blockers
    }

    /// Return what keeps `task` from starting, or `None` if no branch does. If git
    /// cannot say, it fails: the task could start without the files it needs.
    pub fn blocker_of(
        &self,
        task: &Task,
        board: &Board,
    ) -> Result<Option<BranchBlocker>> {
        if !may_be_held(task, board) {
            return Ok(None);
        }
        let own = board.branch_of(task).filter(|own| *own != self.base);
        let Some(own) = own else {
            return Ok(Some(BranchBlocker::Missing {
                goal: board.goal_to_name(task).clone(),
            }));
        };
        let has_begun = self.project.has_branch(own)?;
        let has_steps = |other: &Task| {
            board.branch_of(other) == Some(own) && !other.steps.is_empty()
        };
        if !has_begun && board.tasks().any(has_steps) {
            let renamed = self.renamed(own, board.goal_to_name(task), board)?;
            if renamed.is_some() {
                return Ok(renamed);
            }
        }
        for needed in board.files_from_other_branches(task) {
            if has_begun && self.project.has_commit(own, &needed.commit)? {
                continue;
            }
            let is_merged = self.project.has_commit(self.base, &needed.commit)?;
            let is_gone = !self.project.has_branch(&needed.branch)?;
            if !is_merged && is_gone {
                let renamed = self.renamed(&needed.branch, &needed.goal, board)?;
                if renamed.is_some() {
                    return Ok(renamed);
                }
            }
            // The main branch gets the work first, and the branch of the task after it.
            // A branch that is gone was merged, perhaps as one new commit, or given up.
            let (branch, into) = if !is_merged && !is_gone {
                (&needed.branch, self.base)
            } else if has_begun && !self.project.contains(own, self.base)? {
                (self.base, own)
            } else {
                continue;
            };
            return Ok(Some(BranchBlocker::Unmerged {
                source: needed.source.clone(),
                branch: branch.clone(),
                into: into.clone(),
                is_under_way: false,
            }));
        }
        Ok(None)
    }

    /// Return the blocker for a branch that is gone, if it has another name now and is
    /// not merged under it.
    fn renamed(
        &self,
        old: &BranchName,
        goal: &TaskId,
        board: &Board,
    ) -> Result<Option<BranchBlocker>> {
        let Some(new) = self.project.new_name_of(old)? else {
            return Ok(None);
        };
        if self.project.contains(self.base, &new)? {
            return Ok(None);
        }
        Ok(Some(BranchBlocker::Renamed {
            old: old.clone(),
            new,
            goal: goal.clone(),
            can_be_named: board.get(goal).is_some_and(|goal| !goal.stage.is_terminal()),
        }))
    }
}

/// Return whether the task would start now if its branch allowed it.
pub fn may_be_held(task: &Task, board: &Board) -> bool {
    task.stage == Stage::New
        && board.is_leaf(&task.id)
        && board.readiness(task) == Readiness::Ready
}
