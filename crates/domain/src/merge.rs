//! What a merge is, and whether the person agreed to it.
//!
//! Consent is given for one commit of a branch and for one target. It does not cover
//! later commits, so nothing unseen is merged.

use std::collections::BTreeSet;

use crate::actor::Actor;
use crate::failure::{Failure, Remedy, Result, fail};
use crate::names::BranchName;
use crate::question::{Answer, MergeRequest, Question};
use crate::task::Task;

/// The branches that a folder can be on, or `None` if they are not known.
pub type Branches = Option<BTreeSet<String>>;

/// A merge that a command line is about to make, as far as the line says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merge {
    /// What is merged, or `None` if the line does not name one branch.
    pub source: Option<String>,
    /// What it can go into.
    pub into: Branches,
}

impl Merge {
    /// Return whether it can change that branch. In doubt it can.
    pub fn may_reach(&self, branch: &BranchName) -> bool {
        self.into.as_ref().is_none_or(|into| into.contains(&branch.to_string()))
    }
}

impl Task {
    /// Refuse a merge into the main branch that the person did not agree to. `current`
    /// is what merging the branch of the task means at this moment.
    pub fn check_may_merge(&self, merge: &Merge, current: &MergeRequest) -> Result<()> {
        if let Some(Question { merge: Some(asked), answer: Some(answer), .. }) =
            &self.question
            && let Answer { author: Some(Actor::Person(_)), is_agreed, .. } = answer
        {
            return asked.check_covers(*is_agreed, merge, current);
        }
        let because = format!(
            "nothing is merged into {} before the person agrees.",
            current.base
        );
        Err(Failure::new(because).with(Remedy::AskToMerge(self.id.clone())))
    }
}

impl MergeRequest {
    /// Refuse a merge that is not the one the person was asked about, or that they did
    /// not want.
    fn check_covers(
        &self,
        is_agreed: bool,
        merge: &Merge,
        current: &MergeRequest,
    ) -> Result<()> {
        let MergeRequest { branch, base, .. } = self;
        if !is_agreed {
            return fail(format!(
                "the person does not want {branch} in {base}. Leave the branch as it \
                 is and hand over."
            ));
        }
        if self != current {
            return fail(format!(
                "the person agreed to merge {self}, and now it would be {current}. \
                 Check it and ask again."
            ));
        }
        if merge.source != Some(branch.to_string()) {
            return fail(format!(
                "the person agreed to merge {branch} into {base}, and nothing else. \
                 Type `git merge {branch}`."
            ));
        }
        Ok(())
    }
}
