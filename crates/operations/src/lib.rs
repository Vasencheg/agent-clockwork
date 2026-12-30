//! What can be done on a board, one module for each subject.
//!
//! An act takes what is on the board and the one who acts. It returns the `Change` to
//! save, or why it is refused. None of them writes to the disk.

pub mod delivery;
pub mod planning;
pub mod proposal;
pub mod question;
pub mod recovery;
pub mod resource;
pub mod review;
pub mod role;
pub mod room;
pub mod running;
pub mod stop;
pub mod values;

use cwk_domain::change::Change;
use cwk_domain::failure::{Failure, Remedy, Result, fail};
use cwk_domain::names::TaskId;
use cwk_domain::proposal::ProposalMap;
use cwk_domain::resource::ResourceMap;
use cwk_domain::role::RoleMap;
use cwk_domain::stage::Stage;
use cwk_domain::task::Task;
use cwk_domain::task_change::TaskChange;
use cwk_domain::{actor::Actor, board::Board};

/// What an act judges by.
pub struct Situation<'a> {
    pub actor: &'a Actor,
    pub board: &'a Board,
    pub roles: &'a RoleMap,
    pub proposals: &'a ProposalMap,
    /// What a task can take: declared on this board or for the whole machine.
    pub resources: &'a ResourceMap,
}

/// Refuse a decision on a task that is no more as it was shown to the one who decides.
pub fn check_unchanged(shown: &Task, board: &Board) -> Result<()> {
    let task = board.find(&shown.id)?;
    let decided_on = |task: &Task| {
        (task.stage, task.sent_back, task.provides.clone(), task.question.clone())
    };
    if decided_on(task) == decided_on(shown) {
        return Ok(());
    }
    Err(changed_while_read(&shown.id))
}

fn changed_while_read(id: &TaskId) -> Failure {
    let because =
        format!("{id} changed while you were reading it, so nothing was recorded.");
    Failure::new(because).with(Remedy::ReadAgain(id.clone()))
}

/// Put work that can go on back in the queue, so that an agent is started on it. Work
/// that is still stopped or asks something stays where it is, and so does a goal: its
/// agent is told.
fn ready_for_pickup(change: TaskChange, board: &Board) -> Result<Change> {
    let task = &change.task;
    let is_at_work = task.stage == Stage::InProgress && board.is_leaf(&task.id);
    if !is_at_work || !task.can_continue() {
        return Ok(change.into());
    }
    let mut moved = task.moved(Stage::New, "", "")?;
    moved.events.splice(0..0, change.events);
    Ok(moved.into())
}

/// Return the report with the checks that failed. They need a reason in `despite`, and
/// without them there is nothing to give a reason for. The reason is no report: where
/// that is missing, it stays missing.
fn report_with_failures(
    id: &TaskId,
    failed: &[TaskId],
    report: &str,
    despite: &str,
) -> Result<String> {
    let despite = despite.trim();
    let failed = joined(failed);
    match (failed.is_empty(), despite.is_empty()) {
        (true, true) => Ok(report.to_string()),
        (true, false) => {
            fail(format!("no check of {id} failed, so there is nothing to accept."))
        }
        (false, true) => {
            let because = format!(
                "{failed} did not pass, so {id} is not finished. Send the work back \
                 with a reason."
            );
            Err(Failure::new(because).with(Remedy::GiveReason))
        }
        (false, false) if report.trim().is_empty() => Ok(String::new()),
        (false, false) => {
            Ok(format!("{report}\n\nDespite {failed} not passing: {despite}"))
        }
    }
}

fn built_on_what_changed(id: &TaskId, outdated: &[&TaskId]) -> Failure {
    Failure::new(format!(
        "{id} cannot go on: {} was built on something that has changed since. Send each \
         of those back, saying what changed.",
        joined(outdated)
    ))
}

fn joined<T: ToString>(names: &[T]) -> String {
    names.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
}

/// Return a count as a word: the first time, the second.
fn ordinal(count: u64) -> String {
    match count {
        1 => "first".to_string(),
        2 => "second".to_string(),
        3 => "third".to_string(),
        4 => "fourth".to_string(),
        _ => format!("{count}th"),
    }
}
