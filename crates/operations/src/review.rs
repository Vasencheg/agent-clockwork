//! Accept finished work, or send it back with a reason.
//!
//! No role accepts its own work. Work that was sent back too often is stopped, so that
//! the person settles the dispute.

use cwk_domain::actor::Actor;
use cwk_domain::change::Change;
use cwk_domain::failure::{Failure, Remedy, Result, fail};
use cwk_domain::handoff::Acceptance;
use cwk_domain::names::TaskId;
use cwk_domain::stage::Stage;
use cwk_domain::task::{Halt, HaltKind, MAX_RETURNS, Task};

use crate::{
    Situation, built_on_what_changed, changed_while_read, joined, ordinal,
    report_with_failures,
};

/// Send finished work back. What it delivered counts no more. An agent is started on it
/// again; the one on a goal is told.
pub fn send_back(id: &TaskId, reason: &str, situation: &Situation) -> Result<Change> {
    let board = situation.board;
    let task = board.find(id)?;
    situation.actor.check_may_plan(situation.roles)?;
    if task.stopped_by.is_some() {
        let failure = Failure::new(format!("{id} is stopped already."));
        return Err(failure.with(Remedy::LiftTask(id.clone())));
    }
    if task.stage != Stage::Fixed {
        return fail(format!(
            "{id} is {}. Only work that was handed over can be sent back.",
            task.stage.as_text()
        ));
    }
    if let Some(abandoned) = board.nearest_abandoned(task) {
        return fail(format!(
            "{id} is beneath {abandoned}, which was abandoned. If the work is still \
             needed, create it again beneath an open task."
        ));
    }
    let target = if board.is_leaf(id) { Stage::New } else { Stage::InProgress };
    let mut change = task.moved(target, "", reason)?;
    change.task.sent_back += 1;
    let count = change.task.sent_back;
    if count > MAX_RETURNS {
        // It goes back all the same. The stop keeps it from being started.
        let reason = format!(
            "{reason}\n\nThis work was sent back for the {} time, so it is stopped. \
             Read both sides and decide what is needed, then lift the stop.",
            ordinal(count)
        );
        let halted = change.task.halted(Halt { kind: HaltKind::Escalation, reason });
        change.task = halted.task;
        change.events.extend(halted.events);
    }
    Ok(change.into())
}

/// Accept finished work, and all finished work beneath it. `despite` is the reason to
/// do so although a check failed.
pub fn accept(
    id: &TaskId,
    report: &str,
    despite: &str,
    situation: &Situation,
) -> Result<Change> {
    let board = situation.board;
    let task = board.find(id)?;
    let failed = match acceptance(task, situation) {
        Acceptance::Allowed => Vec::new(),
        Acceptance::FailedChecks(failed) => failed,
        Acceptance::Refused(failure) => return Err(failure),
        Acceptance::UnacceptedProducers(producers) => {
            let named =
                producers.iter().map(|task| format!("{} ({})", task.id, task.title));
            return fail(format!(
                "{id} was built on {}, which is not accepted yet. Accept that first.",
                joined(&named.collect::<Vec<_>>())
            ));
        }
    };
    let report = report_with_failures(id, &failed, report, despite)?;

    let mut change = Change::default();
    let mut members = board.descendants(id);
    members.push(task);
    // What is not `fixed` beneath it was accepted already, or given up.
    members.retain(|member| member.stage == Stage::Fixed);
    for member in members {
        let own_report = if member.id == *id {
            report.clone()
        } else {
            format!("Accepted as part of {id} ({}): {report}", task.title)
        };
        let closed =
            member.moved(Stage::Closed, &own_report, "").map_err(|failure| {
                let because = format!("{} cannot be accepted: {failure}", member.id);
                Failure { because, ..failure }
            })?;
        change.tasks.push(closed.task);
        change.events.extend(closed.events);
    }
    Ok(change)
}

/// Accept finished work although these checks failed. The reason is about them, so it
/// does not count if others have failed by now.
pub fn accept_despite(
    id: &TaskId,
    failed: &[TaskId],
    reason: &str,
    situation: &Situation,
) -> Result<Change> {
    let has_changed = match acceptance(situation.board.find(id)?, situation) {
        Acceptance::Allowed => true,
        Acceptance::FailedChecks(current) => current != failed,
        Acceptance::Refused(_) | Acceptance::UnacceptedProducers(_) => false,
    };
    if has_changed {
        return Err(changed_while_read(id));
    }
    accept(id, "accepted", reason, situation)
}

/// Return whether this actor may accept the work now.
pub fn acceptance(task: &Task, situation: &Situation) -> Acceptance {
    let board = situation.board;
    if let Err(failure) = check_acceptable(task, situation) {
        return Acceptance::Refused(failure);
    }
    if let Some(unaccepted) = board.unaccepted_producers(task) {
        let producers = unaccepted.producers.iter().filter_map(|id| board.get(id));
        return Acceptance::UnacceptedProducers(producers.cloned().collect());
    }
    let failed = board.failed_checks(task);
    if failed.is_empty() {
        Acceptance::Allowed
    } else {
        Acceptance::FailedChecks(failed)
    }
}

/// Refuse work that this actor cannot accept, or that cannot be accepted yet.
fn check_acceptable(task: &Task, situation: &Situation) -> Result<()> {
    let Situation { actor, board, .. } = situation;
    let id = &task.id;
    actor.check_may_plan(situation.roles)?;
    if matches!(actor, Actor::Agent(role) if *role == task.role) {
        return fail(format!(
            "{id} is {}'s own work, and no one accepts their own work. Another planner \
             or a person has to do it.",
            task.role
        ));
    }
    // The finished tasks beneath it are accepted with it.
    let is_own = |member: &&Task| {
        member.stage == Stage::Fixed
            && matches!(actor, Actor::Agent(role) if *role == member.role)
    };
    if let Some(own) = board.descendants(id).into_iter().find(is_own) {
        return fail(format!(
            "{} beneath {id} is {}'s own work, and no one accepts their own work. \
             Another planner or a person has to do it.",
            own.id, own.role
        ));
    }
    if task.stage != Stage::Fixed {
        task.stage.check_move(Stage::Closed, "accepted", "")?;
        return fail(format!("{id} is already {}.", task.stage.as_text()));
    }
    let unfinished = board.unfinished_beneath(id);
    if !unfinished.is_empty() {
        return fail(format!(
            "{id} has unfinished tasks beneath it again: {}. Accept it after they are \
             finished.",
            joined(&unfinished)
        ));
    }
    let mut outdated = board.outdated_beneath(id);
    if outdated.is_empty() && board.is_out_of_date(task) {
        outdated.push(id);
    }
    if !outdated.is_empty() {
        return Err(built_on_what_changed(id, &outdated));
    }
    Ok(())
}
