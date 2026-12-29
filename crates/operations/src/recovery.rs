//! What becomes of a task whose agent has ended without handing it over.
//!
//! The task goes back to the queue and is started again. After several losses it is
//! stopped for the person: the cause is then likely the machine and not chance.

use cwk_domain::agent_status::AgentStatus;
use cwk_domain::change::Change;
use cwk_domain::conversation::Conversation;
use cwk_domain::failure::{Failure, Remedy, Result, fail};
use cwk_domain::names::TaskId;
use cwk_domain::stage::Stage;
use cwk_domain::task::{Halt, HaltKind, MAX_AGENT_LOSSES, Task};

use crate::{Situation, ordinal};

/// Put a task back in the queue whose agent is gone. Where that is not certain it is
/// refused, so that the work is not done twice.
pub fn requeue_after_loss(
    id: &TaskId,
    agent: &AgentStatus,
    situation: &Situation,
) -> Result<Change> {
    let board = situation.board;
    let task = board.find(id)?;
    situation.actor.check_may_plan(situation.roles)?;
    if task.stage != Stage::InProgress {
        return fail(format!(
            "{id} is {}. Only work in progress can lose its agent.",
            task.stage.as_text()
        ));
    }
    if !board.is_leaf(id) {
        return fail(format!("{id} is done by the tasks beneath it, not by an agent."));
    }
    if task.stopped_by.is_some() {
        let failure = Failure::new(format!("{id} is stopped already."));
        return Err(failure.with(Remedy::LiftTask(id.clone())));
    }
    let reason = check_is_gone(agent).map_err(|why| {
        Failure::new(format!(
            "{id} may still have an agent: {why}. The work would be done twice."
        ))
    })?;
    let lost = without_agent(task);
    if lost.agents_lost > MAX_AGENT_LOSSES {
        return Ok(stopped_after_losses(&lost, &reason));
    }
    let reason = format!("{reason} The task starts again.");
    Ok(lost.moved(Stage::New, "", &reason)?.into())
}

/// Record that the planner of a goal is gone, before it is started again. The goal
/// stays in progress, because the work beneath it goes on.
pub fn record_planner_loss(
    id: &TaskId,
    agent: &AgentStatus,
    situation: &Situation,
) -> Result<Change> {
    let board = situation.board;
    let task = board.find(id)?;
    situation.actor.check_may_plan(situation.roles)?;
    if board.is_leaf(id) {
        return fail(format!("{id} has no tasks beneath it, so it has no planner."));
    }
    if task.stage != Stage::InProgress || task.stopped_by.is_some() {
        return fail(format!("{id} is not in progress, so it needs no planner."));
    }
    let reason = check_is_gone(agent).map_err(|why| {
        Failure::new(format!(
            "{id} may still have a planner: {why}. A second one is not started."
        ))
    })?;
    if *agent == AgentStatus::NotStarted && !task.has_had_agent() {
        return fail(format!("no planner was ever started on {id}."));
    }
    let lost = without_agent(task);
    if lost.agents_lost > MAX_AGENT_LOSSES {
        return Ok(stopped_after_losses(&lost, &reason));
    }
    Ok(Change { tasks: vec![lost], ..Change::default() })
}

/// Return the task with one more agent lost. That agent may have ended before it read
/// the rules it was given, so they are not taken for known.
fn without_agent(task: &Task) -> Task {
    let conversation = task.conversation.clone();
    let conversation = conversation
        .map(|conversation| Conversation { rules: String::new(), ..conversation });
    Task { agents_lost: task.agents_lost + 1, conversation, ..task.clone() }
}

fn stopped_after_losses(task: &Task, reason: &str) -> Change {
    let reason = format!(
        "{reason} This happened for the {} time, so the task is stopped. Check the \
         machine and the agent's setup, then lift the stop.",
        ordinal(task.agents_lost)
    );
    task.halted(Halt { kind: HaltKind::Environment, reason }).into()
}

/// Return how the agent went, or as an error why it may still be there.
fn check_is_gone(agent: &AgentStatus) -> std::result::Result<String, String> {
    let is_running =
        |state| Err(format!("an agent is still running, and it is {state}"));
    match agent {
        AgentStatus::Exited { reason, code } => {
            let code = code.map(|code| format!(", {code}")).unwrap_or_default();
            Ok(format!(
                "the agent on this task ended ({reason}{code}) without handing over."
            ))
        }
        AgentStatus::NotStarted => {
            Ok("no agent is running for this task any more, and \
                                       nothing was handed over."
                .to_string())
        }
        AgentStatus::Starting | AgentStatus::Working { .. } => is_running("working"),
        AgentStatus::Idle { .. } => is_running("waiting for its next message"),
        AgentStatus::Blocked { .. } => is_running("stopped, waiting for something"),
        AgentStatus::Faulted { .. } => is_running("stopped on an error"),
        AgentStatus::Unreported { because }
        | AgentStatus::Untracked { because }
        | AgentStatus::Unreachable { because } => Err(because.clone()),
    }
}
