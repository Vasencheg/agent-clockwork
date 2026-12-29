//! Stop a task until the person or a planner decides, and let it go on. A stopped task
//! keeps its stage.

use cwk_domain::change::Change;
use cwk_domain::failure::{Result, fail};
use cwk_domain::names::TaskId;
use cwk_domain::task::{Halt, HaltKind};

use crate::{Situation, ready_for_pickup};

/// Stop a task, with a reason for the one who lets it go on later.
pub fn halt(
    id: &TaskId,
    kind: HaltKind,
    reason: &str,
    situation: &Situation,
) -> Result<Change> {
    let task = situation.board.find(id)?;
    if !task.is_done_by(situation.actor) {
        return fail(format!(
            "{id} belongs to {role}. Only {role} or a person can stop it.",
            role = task.role
        ));
    }
    if reason.trim().is_empty() {
        return fail(format!(
            "stopping {id} needs a reason. Write what happened and what has to be \
             decided."
        ));
    }
    if task.stage.is_terminal() {
        let stage = task.stage.as_text();
        return fail(format!("{id} is {stage}, so there is nothing to stop."));
    }
    if task.stopped_by.is_some() {
        return fail(format!("{id} is stopped already."));
    }
    Ok(task.halted(Halt { kind, reason: reason.to_string() }).into())
}

/// Let a stopped task go on.
pub fn lift(id: &TaskId, situation: &Situation) -> Result<Change> {
    let task = situation.board.find(id)?;
    if task.stopped_by.is_none() {
        return fail(format!("{id} is not stopped."));
    }
    situation.actor.check_may_plan(situation.roles)?;
    ready_for_pickup(task.lifted(), situation.board)
}
