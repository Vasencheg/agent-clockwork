//! Hand a finished task over with all that it promised.
//!
//! It is refused while a promise is missing, a value is not of its type, or work
//! beneath it is unfinished.

use cwk_domain::board::Board;
use cwk_domain::change::Change;
use cwk_domain::contract::{
    BuiltOn, ContractRef, Delivery, PathKind, Provenance, ProvenanceKind,
};
use cwk_domain::event::Event;
use cwk_domain::failure::{Failure, Remedy, Result, fail};
use cwk_domain::handoff::Handover;
use cwk_domain::names::{BranchName, RoleName, TaskId};
use cwk_domain::proposal::Resolution;
use cwk_domain::readiness::Readiness;
use cwk_domain::stage::Stage;
use cwk_domain::task::Task;
use cwk_domain::task_change::TaskChange;

use crate::{Situation, joined, report_with_failures, running, values};

/// What the folder of the task shows at that moment.
#[derive(Debug, Clone, Default)]
pub struct HandedOverFiles {
    /// The paths among the values that exist.
    pub paths: Vec<(String, PathKind)>,
    pub uncommitted: Vec<String>,
    /// Where the paths were looked up, if not in the folder: the work is merged.
    pub merged_into: Vec<BranchName>,
    /// Why the files are not those of the task, if its folder is on another branch.
    pub misplaced: Option<Failure>,
}

/// Hand a task over. `room` is the role that has the planning room.
///
/// A goal gets what it promised from the work beneath it. A task that is done in the
/// room was never started, so it and the goals above it begin here.
pub fn hand_off(
    id: &TaskId,
    handover: &Handover,
    files: &HandedOverFiles,
    room: Option<&RoleName>,
    situation: &Situation,
) -> Result<Change> {
    let board = situation.board;
    let task = board.find(id)?;
    if !task.is_done_by(situation.actor) {
        return fail(format!(
            "{id} belongs to {role}. Only {role} or a person can hand it over.",
            role = task.role
        ));
    }
    task.check_may_run_commands()?;
    if !task.stage.is_terminal() && task.pending_question().is_some() {
        return fail(format!(
            "{id} has a question that is not answered. Hand it over after the answer."
        ));
    }
    let mut begun = Change::default();
    if room.is_some_and(|role| board.is_planned_in_room(task, role)) {
        if board.readiness(task) != Readiness::Ready {
            let failure = Failure::new(format!("{id} is not ready to start."));
            return Err(failure.with(Remedy::ShowTask(id.clone())));
        }
        begun = running::begin(task, board)?;
    }
    let task = begun.tasks.first().unwrap_or(task);
    if task.stage == Stage::New {
        return fail(format!(
            "{id} is new: not started, or put back while you worked. Your work is \
             kept. End your turn: you are told when it is yours."
        ));
    }
    if task.stage == Stage::Fixed {
        return fail(format!(
            "{id} was handed over already. To change it, it has to be sent back first."
        ));
    }
    check_beneath(id, board)?;
    if let Some(misplaced) = &files.misplaced {
        return Err(misplaced.clone());
    }
    if !files.uncommitted.is_empty() {
        return fail(format!(
            "not committed: {}. Make a checkpoint and hand over again. If the change is \
             not yours, ask the person.",
            files.uncommitted.join(", ")
        ));
    }
    check_proposals(id, situation)?;
    let failed = board.failed_beneath(id);
    let report =
        report_with_failures(id, &failed, &handover.report, &handover.despite)?;

    let mut delivered = with_deliveries(task, handover, files)?;
    if delivered.task.built_on.is_empty() {
        // The task was begun without a record of what it was given.
        delivered.task.built_on = board.inputs_of(task);
    }
    let filled = filled_from_beneath(delivered.task, board)?;
    let moved = filled
        .moved(Stage::Fixed, &report, "")
        .map_err(|failure| explain_missing(failure, filled.id.clone(), board))?;

    let goals = begun.tasks.into_iter().skip(1);
    let events = [begun.events, delivered.events, moved.events].concat();
    let tasks = [moved.task].into_iter().chain(goals).collect();
    Ok(Change { tasks, events, ..Change::default() })
}

/// Refuse while work beneath the task is unfinished, or out of date.
fn check_beneath(id: &TaskId, board: &Board) -> Result<()> {
    let unfinished = board.unfinished_beneath(id);
    if !unfinished.is_empty() {
        return fail(format!(
            "{id} has unfinished tasks beneath it: {}. Hand it over after they are \
             finished.",
            joined(&unfinished)
        ));
    }
    let outdated = board.outdated_beneath(id);
    if !outdated.is_empty() {
        return Err(crate::built_on_what_changed(id, &outdated));
    }
    Ok(())
}

/// Refuse to finish a goal while a proposal beneath it is open. The author of a single
/// task does not decide on proposals.
fn check_proposals(id: &TaskId, situation: &Situation) -> Result<()> {
    if situation.board.is_leaf(id) {
        return Ok(());
    }
    let filed = situation.board.proposals_under(id, situation.proposals);
    let undecided =
        filed.iter().filter(|proposal| proposal.resolution == Resolution::Open);
    let named: Vec<String> = undecided
        .map(|proposal| format!("{} ({})", proposal.id, proposal.title))
        .collect();
    if named.is_empty() {
        return Ok(());
    }
    let because = format!("{id} has undecided proposals: {}.", named.join(", "));
    Err(Failure::new(because).with(Remedy::DecideProposals))
}

/// Return the task with the values that were given for its promises.
fn with_deliveries(
    task: &Task,
    handover: &Handover,
    files: &HandedOverFiles,
) -> Result<TaskChange> {
    let mut change = TaskChange { task: task.clone(), events: Vec::new() };
    if handover.deliveries.is_empty() {
        return Ok(change);
    }
    let provenance = provenance_of(task, handover)?;
    for (name, value) in &handover.deliveries {
        let Some(promise) = task.promise(name) else {
            return fail(format!(
                "{} did not promise {name}. Deliver what was promised, and put the rest \
                 in the report.",
                task.id
            ));
        };
        values::check(name, value, promise.kind, &files.paths).map_err(|failure| {
            if files.merged_into.is_empty() || !promise.kind.names_path() {
                return failure;
            }
            let because = failure.because;
            let branches = joined(&files.merged_into);
            Failure::new(format!("{because} It was looked for in {branches}."))
        })?;
        let value = value.trim().to_string();
        let delivery = Delivery { value, provenance: provenance.clone() }.checked()?;
        change.task = change.task.with_delivery(name, delivery);
        let contract = ContractRef { task: task.id.clone(), name: name.clone() };
        change.events.push(Event::ContractDelivered { contract });
    }
    Ok(change)
}

/// Return where the values came from. It is never guessed.
fn provenance_of(task: &Task, handover: &Handover) -> Result<Provenance> {
    let Some(made) = handover.made else {
        let because = "it is not said how the values were made: by code, by hand, or \
                       outside this board.";
        return Err(Failure::new(because).with(Remedy::NameProvenance));
    };
    let source = handover.source.clone();
    if source.trim().is_empty() {
        let because = "it is not said where the values came from: the program, the \
                       person, the datasheet or the bench.";
        return Err(Failure::new(because).with(Remedy::NameProvenance));
    }
    Ok(match made {
        ProvenanceKind::Hand => Provenance::Hand { source },
        ProvenanceKind::Outside => Provenance::Outside { source },
        ProvenanceKind::Code => {
            let Some(last) = task.steps.last() else {
                let because = format!(
                    "{} has no checkpoint, so no commit can be named for the value. \
                     Make one, unless it is a verdict or a decision, made by hand.",
                    task.id
                );
                return Err(Failure::new(because).with(Remedy::NameProvenance));
            };
            Provenance::Code { source, commit: last.commit.clone() }
        }
    })
}

/// Return a goal with what the work beneath it delivered for its promises. A task
/// without others beneath it stays as it is.
fn filled_from_beneath(task: Task, board: &Board) -> Result<Task> {
    if board.is_leaf(&task.id) {
        return Ok(task);
    }
    let mut filled = Task { built_on: Vec::new(), ..task.clone() };
    for promise in task.provides.iter().filter(|promise| !promise.is_met()) {
        let mut of_other_type = None;
        for child in board.descendants(&task.id) {
            let Some(made) = child.promise(&promise.name) else {
                continue;
            };
            let Some(delivery) = &made.delivery else {
                continue;
            };
            if child.stage == Stage::Abandoned {
                continue;
            }
            if made.kind != promise.kind {
                of_other_type = Some(format!(
                    "{} promised {} as {}, and {} delivered it as {}. Deliver it for {} \
                     as {}.",
                    task.id,
                    promise.name,
                    promise.kind,
                    child.id,
                    made.kind,
                    task.id,
                    promise.kind
                ));
                continue;
            }
            filled = filled.with_delivery(&promise.name, delivery.clone());
            filled.built_on.push(BuiltOn {
                source: ContractRef {
                    task: child.id.clone(),
                    name: promise.name.clone(),
                },
                delivery: delivery.clone(),
                round: Some(child.sent_back),
            });
            of_other_type = None;
            break;
        }
        if let Some(because) = of_other_type {
            return fail(because);
        }
    }
    Ok(filled)
}

/// Return the refusal of a goal that promised what no task beneath it does.
fn explain_missing(failure: Failure, id: TaskId, board: &Board) -> Failure {
    let Some(missing) = board.unproduced_contracts(&id) else {
        return failure;
    };
    let explanation = if missing.abandoned.is_empty() {
        "Add a task that promises it.".to_string()
    } else {
        format!(
            "It was promised by {}, which was abandoned, so a new task has to promise \
             it.",
            joined(&missing.abandoned)
        )
    };
    Failure::new(format!(
        "{id} promised {}, and no task beneath it delivers that. {explanation}",
        joined(&missing.names)
    ))
}
