//! Start a task, and record what happens while it is worked on.
//!
//! Here it is only decided whether a task may start. The agent is started by the
//! `application` crate, and the task is saved after that.

use std::collections::BTreeSet;

use cwk_domain::board::Board;
use cwk_domain::branch_blocker::BranchBlocker;
use cwk_domain::change::Change;
use cwk_domain::conversation::{Conversation, Provider};
use cwk_domain::event::Event;
use cwk_domain::failure::{Failure, Remedy, Result, fail};
use cwk_domain::names::{RoleName, TaskId};
use cwk_domain::readiness::Readiness;
use cwk_domain::resource::{ExternalUsage, as_list};
use cwk_domain::stage::Stage;
use cwk_domain::task::{Step, Task};
use cwk_domain::worktree::WorktreePool;

use crate::{Situation, joined};

/// What is around a board when one of its tasks is to start.
pub struct Surroundings<'a> {
    /// The role that has the planning room.
    pub room: Option<&'a RoleName>,
    /// Paused tasks that need no folder now.
    pub released: &'a BTreeSet<TaskId>,
    /// What other projects and the person hold.
    pub external_usage: &'a ExternalUsage,
    /// The folders of the agents, or `None` where they share one.
    pub worktree_pool: Option<&'a WorktreePool>,
    /// What keeps the task from starting because of its branch.
    pub blocker: Option<&'a BranchBlocker>,
}

/// Mark a task as in progress, and the goals above it. How many tasks run at once is
/// not asked: the one who names a task wants it to start.
pub fn start(
    id: &TaskId,
    surroundings: &Surroundings,
    situation: &Situation,
) -> Result<Change> {
    let board = situation.board;
    let task = board.find(id)?;
    situation.actor.check_may_plan(situation.roles)?;
    if !board.is_leaf(id) {
        return fail(format!(
            "{id} has tasks beneath it, and those are started instead. After they are \
             finished, its planner hands it over."
        ));
    }
    if task.stage != Stage::New {
        let failure = Failure::new(format!(
            "{id} is {}. Only a new task is started.",
            task.stage.as_text()
        ));
        return Err(failure.with(Remedy::ShowTask(id.clone())));
    }
    if surroundings.room.is_some_and(|role| board.is_planned_in_room(task, role)) {
        let because = format!(
            "{id} belongs to {}, who works in the room, so no other agent is started on \
             it.",
            task.role
        );
        return Err(Failure::new(because).with(Remedy::OpenRoom));
    }
    if board.readiness(task) != Readiness::Ready {
        let failure = Failure::new(format!("{id} is not ready to start."));
        return Err(failure.with(Remedy::ShowTask(id.clone())));
    }
    if let Some(blocker) = surroundings.blocker {
        return Err(blocker.as_failure().after(&format!("{id} is not started")));
    }
    check_resources(task, surroundings.external_usage, situation)?;
    check_folder(task, surroundings, situation)?;
    begin(task, board)
}

/// Mark a task and the goals above it as in progress. The task is the first one of the
/// change. A goal gets no agent of its own by that.
pub(crate) fn begin(task: &Task, board: &Board) -> Result<Change> {
    let mut begun = task.moved(Stage::InProgress, "", "")?;
    begun.task.built_on = board.inputs_of(task);
    let mut change = Change::from(begun);
    for goal in board.ancestors(&task.id) {
        if goal.stage == Stage::New {
            let begun = goal.moved(Stage::InProgress, "", "")?;
            change.tasks.push(begun.task);
            change.events.extend(begun.events);
        }
    }
    Ok(change)
}

/// Refuse while something that the task takes is not declared, or not free.
fn check_resources(
    task: &Task,
    external_usage: &ExternalUsage,
    situation: &Situation,
) -> Result<()> {
    let (id, board) = (&task.id, situation.board);
    for name in &task.resources {
        let Some(declared) = situation.resources.get(name) else {
            let because =
                format!("{id} needs {name}, which is not declared on this board.");
            let remedy = Remedy::DeclareResource(name.clone());
            return Err(Failure::new(because).with(remedy));
        };
        if board.free_capacity(declared, external_usage) == 0 {
            return fail(format!(
                "{id} needs {name}, and none is free. It is held by {}.",
                as_list(&board.holders(name, external_usage))
            ));
        }
    }
    Ok(())
}

/// Refuse while another task is worked on in the folder that this one needs.
fn check_folder(
    task: &Task,
    surroundings: &Surroundings,
    situation: &Situation,
) -> Result<()> {
    let (id, board) = (&task.id, situation.board);
    if let Some(pool) = surroundings.worktree_pool {
        let occupants = pool.other_tasks_on_branch(task, board, surroundings.released);
        if occupants.is_empty() {
            return Ok(());
        }
        return fail(format!(
            "{} is worked on in the same branch, {}. Wait until that is handed over.",
            joined(&occupants),
            board.folder_branch(task, &pool.base)
        ));
    }
    let mut others: Vec<&TaskId> =
        board.started().into_iter().map(|other| &other.id).collect();
    others.retain(|other| !surroundings.released.contains(other));
    if others.is_empty() {
        return Ok(());
    }
    fail(format!(
        "{id} is not started: the folder is used by {}. Wait until that is handed over.",
        joined(&others)
    ))
}

/// Return the task that something is to be kept as evidence with.
pub fn task_for_evidence<'a>(
    id: &TaskId,
    situation: &Situation<'a>,
) -> Result<&'a Task> {
    let task = situation.board.find(id)?;
    if task.is_done_by(situation.actor) {
        return Ok(task);
    }
    let role = &task.role;
    fail(format!(
        "{id} belongs to {role}. Only {role} or a person can attach evidence to it."
    ))
}

/// Record a commit on its task. `room` is the role that has the planning room.
///
/// A task that was answered or lifted is new again while its agent is in the same turn,
/// and that work can be committed too.
pub fn record_step(
    id: &TaskId,
    step: Step,
    room: Option<&RoleName>,
    situation: &Situation,
) -> Result<Change> {
    let board = situation.board;
    let task = board.find(id)?;
    if !task.is_done_by(situation.actor) {
        return fail(format!(
            "{id} belongs to {role}. Only {role} or a person can record a checkpoint.",
            role = task.role
        ));
    }
    let is_under_way = task.stage == Stage::InProgress
        || (task.stage == Stage::New && task.has_had_agent());
    let is_in_room = room.is_some_and(|role| board.is_planned_in_room(task, role));
    if !is_under_way && !is_in_room {
        return fail(format!(
            "{id} is {}. A checkpoint is recorded only for work in progress.",
            task.stage.as_text()
        ));
    }
    let step = step.checked()?;
    let event = Event::StepTaken {
        task: id.clone(),
        role: task.role.clone(),
        step: step.clone(),
    };
    let steps = task.steps.iter().cloned().chain([step]).collect();
    let task = Task { steps, ..task.clone() };
    Ok(Change { tasks: vec![task], events: vec![event], ..Change::default() })
}

/// Record the conversation that an agent program has opened for a task in progress.
/// `rules` is the digest of the rules given in it, or an empty text.
pub fn record_conversation(
    id: &TaskId,
    name: &str,
    provider: Provider,
    rules: &str,
    board: &Board,
) -> Result<Change> {
    let task = board.find(id)?;
    if task.stage != Stage::InProgress {
        return fail(format!(
            "{id} is {}. A conversation is recorded only for work in progress.",
            task.stage.as_text()
        ));
    }
    if task
        .conversation
        .as_ref()
        .is_some_and(|conversation| conversation.is_same(name, provider))
    {
        return Ok(Change::default());
    }
    let conversation = Conversation {
        name: name.to_string(),
        provider,
        losses_at_start: task.agents_lost,
        rules: rules.to_string(),
    };
    let task = Task { conversation: Some(conversation), ..task.clone() };
    Ok(Change { tasks: vec![task], ..Change::default() })
}
