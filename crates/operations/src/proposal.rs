//! File a proposal, and decide what becomes of it.
//!
//! Every role can file one. Only a planner or a person makes a task of it or turns it
//! down.

use cwk_domain::actor::Actor;
use cwk_domain::change::Change;
use cwk_domain::event::Event;
use cwk_domain::failure::{Failure, Remedy, Result, fail};
use cwk_domain::names::{BranchName, ProposalId};
use cwk_domain::proposal::{Proposal, ProposalMap};
use cwk_domain::task::Task;

use crate::{Situation, planning};

/// File a proposal.
pub fn new(proposal: Proposal, situation: &Situation) -> Result<Change> {
    let proposal = proposal.checked()?;
    if situation.proposals.contains_key(&proposal.id) {
        return fail(format!("{} is already filed. Use another ID.", proposal.id));
    }
    if let Actor::Agent(role) = situation.actor
        && *role != proposal.author
    {
        return fail(format!(
            "{} is given as the author, but {role} is filing this. File it under your \
             own role.",
            proposal.author
        ));
    }
    if let Some(task) = &proposal.task
        && situation.board.get(task).is_none()
    {
        let because = format!("there is no task {task} on this board.");
        return Err(Failure::new(because).with(Remedy::ListTasks));
    }
    let event = Event::ProposalFiled {
        proposal: proposal.id.clone(),
        author: proposal.author.clone(),
    };
    Ok(Change { proposals: vec![proposal], events: vec![event], ..Change::default() })
}

/// Make a task of a proposal. `plan` builds it from the proposal. Both are changed
/// together, so a proposal that was taken always names its task.
pub fn take(
    id: &ProposalId,
    base: &BranchName,
    role_check: Result<()>,
    plan: impl FnOnce(&Proposal) -> Task,
    situation: &Situation,
) -> Result<Change> {
    let proposal = find(id, situation.proposals)?;
    let task = plan(proposal);
    let task_id = task.id.clone();
    let mut change = planning::new(task, base, role_check, situation)?;
    change.proposals.push(proposal.accepted(task_id.clone())?);
    change
        .events
        .push(Event::ProposalResolved { proposal: id.clone(), became: Some(task_id) });
    Ok(change)
}

/// Turn a proposal down, with a reason for its author.
pub fn reject(id: &ProposalId, reason: &str, situation: &Situation) -> Result<Change> {
    let proposal = find(id, situation.proposals)?;
    situation.actor.check_may_plan(situation.roles)?;
    let rejected = proposal.rejected(reason)?;
    let event = Event::ProposalResolved { proposal: id.clone(), became: None };
    Ok(Change { proposals: vec![rejected], events: vec![event], ..Change::default() })
}

/// Return the proposal, or the refusal for an ID that is not on the board.
pub fn find<'a>(id: &ProposalId, proposals: &'a ProposalMap) -> Result<&'a Proposal> {
    proposals.get(id).ok_or_else(|| {
        Failure::new(format!("There is no proposal {id} on this board."))
            .with(Remedy::ListProposals)
    })
}
