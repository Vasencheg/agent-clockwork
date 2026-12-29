//! Proposals: work that a role suggests, until it is decided on. They are kept apart
//! from tasks, so that an idea is no duty yet.

use std::collections::BTreeMap;

use crate::board::Board;
use crate::failure::{Result, fail};
use crate::names::{ProposalId, RoleName, TaskId};

/// What became of a proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    Open,
    /// It became this task.
    Accepted(TaskId),
    /// It was turned down for this reason.
    Rejected(String),
}

/// One suggestion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub id: ProposalId,
    pub title: String,
    pub author: RoleName,
    /// The reason for it.
    pub why: String,
    /// The task it came up on.
    pub task: Option<TaskId>,
    pub resolution: Resolution,
}

impl Proposal {
    /// Return the proposal, or refuse one without a title, or rejected for no reason.
    pub fn checked(self) -> Result<Proposal> {
        if self.title.trim().is_empty() {
            return fail("a proposal needs a title");
        }
        if matches!(&self.resolution, Resolution::Rejected(reason) if reason.trim().is_empty())
        {
            return fail("a rejected proposal needs a reason");
        }
        Ok(self)
    }

    /// Return the brief of the task made of it: its reason, then what the planner adds.
    pub fn as_brief(&self, addition: &str) -> String {
        let parts = [self.why.as_str(), addition];
        parts
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    /// Return the proposal as the reason of this task. It is decided once.
    pub fn accepted(&self, task: TaskId) -> Result<Proposal> {
        self.resolved(Resolution::Accepted(task))
    }

    /// Return the proposal turned down for this reason. It is decided once.
    pub fn rejected(&self, reason: &str) -> Result<Proposal> {
        self.resolved(Resolution::Rejected(reason.to_string()))
    }

    fn resolved(&self, resolution: Resolution) -> Result<Proposal> {
        if self.resolution != Resolution::Open {
            return fail(format!("proposal {} is already resolved", self.id));
        }
        Proposal { resolution, ..self.clone() }.checked()
    }
}

/// All proposals of a board.
pub type ProposalMap = BTreeMap<ProposalId, Proposal>;

/// Return the proposals that wait for a decision.
pub fn open_proposals(proposals: &ProposalMap) -> Vec<Proposal> {
    proposals
        .values()
        .filter(|item| item.resolution == Resolution::Open)
        .cloned()
        .collect()
}

impl Board {
    /// Return the proposals, decided or not, that came up on a task or beneath it.
    pub fn proposals_under(
        &self,
        id: &TaskId,
        proposals: &ProposalMap,
    ) -> Vec<Proposal> {
        let tree = self.tree(id);
        let is_under = |item: &&Proposal| {
            item.task.as_ref().is_some_and(|task| tree.contains(task))
        };
        proposals.values().filter(is_under).cloned().collect()
    }

    /// Return whether an unfinished goal above the proposal will have it decided. Such
    /// a goal cannot be handed over before that, so no call is made for the proposal.
    pub fn is_decided_with_goal(&self, proposal: &Proposal) -> bool {
        let Some(task) = proposal.task.as_ref().and_then(|id| self.get(id)) else {
            return false;
        };
        let mut goals = self.ancestors(&task.id);
        goals.push(task);
        goals.iter().any(|goal| !self.is_leaf(&goal.id) && !goal.stage.is_terminal())
    }
}
