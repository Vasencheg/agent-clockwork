//! Put a task on the board, edit it, say how soon it is wanted, or give it up. Only a
//! planner or a person does that.

use std::collections::BTreeSet;

use cwk_domain::board::Board;
use cwk_domain::change::Change;
use cwk_domain::contract::ContractRef;
use cwk_domain::failure::{Failure, Remedy, Result, fail};
use cwk_domain::names::{BranchName, TaskId};
use cwk_domain::stage::{Priority, Stage};
use cwk_domain::task::Task;
use cwk_domain::task_change::TaskEdit;

use crate::{Situation, joined};

/// Put a new task on the board.
///
/// What it needs has to be there: the parent, the resources, and the promises of other
/// tasks. Without them it would wait, and no one would see for what. All work has a
/// branch, so that it can be paused, and nothing gets into `base`, the main branch, by
/// itself. `role_check` says whether the file of its role is in order.
pub fn new(
    task: Task,
    base: &BranchName,
    role_check: Result<()>,
    situation: &Situation,
) -> Result<Change> {
    let Situation { actor, board, roles, resources, .. } = situation;
    actor.check_may_plan(roles)?;
    if board.get(&task.id).is_some() {
        return fail(format!("{} is already on this board. Use another ID.", task.id));
    }
    if !roles.contains_key(&task.role) {
        let known: Vec<_> = roles.keys().collect();
        let known = if known.is_empty() { "none".to_string() } else { joined(&known) };
        return fail(format!(
            "{} is not a role on this board. It has: {known}.",
            task.role
        ));
    }
    role_check?;
    let undeclared: Vec<_> =
        task.resources.iter().filter(|name| !resources.contains_key(name)).collect();
    if let Some(first) = undeclared.first() {
        let because = format!("{} is not declared on this board.", joined(&undeclared));
        return Err(
            Failure::new(because).with(Remedy::DeclareResource((*first).clone()))
        );
    }
    for needed in &task.requires {
        check_is_promised(needed, board)?;
        check_can_wait(&task, needed, board)?;
    }
    let parent = match &task.parent {
        None => None,
        Some(id) => Some(board.get(id).ok_or_else(|| {
            let because = format!(
                "{id} is not on this board, so it cannot be the parent of {}.",
                task.id
            );
            Failure::new(because).with(Remedy::ListTasks)
        })?),
    };
    if let Some(parent) = parent
        && let Some(abandoned) = board.nearest_abandoned(parent)
    {
        return fail(format!(
            "{} is beneath {abandoned}, which was abandoned. If the work is still \
             needed, create it again beneath an open task.",
            task.id
        ));
    }
    let inherited = parent.and_then(|parent| board.branch_of(parent));
    let branch = task.branch.as_ref().or(inherited);
    if branch.is_none_or(|branch| branch == base) {
        return Err(match parent {
            None => Failure::new(
                "no branch is named for this work, such as feat/factory-reset, or \
                 chore/count-files if no file changes.",
            )
            .with(Remedy::NameNewBranch),
            Some(parent) => {
                let because =
                    format!("{} has no branch that this work could take.", parent.id);
                let goal = board.goal_to_name(parent).clone();
                Failure::new(because).with(Remedy::NameBranch(goal))
            }
        });
    }
    let task = Task { created_by: Some((*actor).clone()), ..task }.checked()?;
    Ok(Change { tasks: vec![task], ..Change::default() })
}

/// Refuse a contract that no task will deliver, and say what the named task does
/// promise.
fn check_is_promised(needed: &ContractRef, board: &Board) -> Result<()> {
    let Some(producer) = board.get(&needed.task) else {
        let because = format!("{} is not on this board, so {needed} is", needed.task);
        return Err(
            Failure::new(format!("{because} never delivered.")).with(Remedy::ListTasks)
        );
    };
    if producer.promise(&needed.name).is_some() {
        if let Some(abandoned) = board.nearest_abandoned(producer) {
            return fail(format!(
                "{abandoned} was abandoned, so {needed} is never delivered."
            ));
        }
        return Ok(());
    }
    let promised: Vec<_> =
        producer.provides.iter().map(|contract| &contract.name).collect();
    let promised =
        if promised.is_empty() { "nothing".to_string() } else { joined(&promised) };
    fail(format!(
        "{} does not promise {}. It promises: {promised}.",
        producer.id, needed.name
    ))
}

/// Refuse to wait for something that is delivered only after the task itself, or after
/// a goal above it.
fn check_can_wait(task: &Task, needed: &ContractRef, board: &Board) -> Result<()> {
    let mut later = BTreeSet::from([task.id.clone()]);
    // A new task is not on the board yet, but its parent is.
    if let Some(parent) = &task.parent {
        later.insert(parent.clone());
        later.extend(board.ancestors(parent).iter().map(|goal| goal.id.clone()));
    }
    if board.comes_after(&needed.task, &later) {
        return fail(format!(
            "{needed} is delivered only after this work, so waiting for it would never \
             end."
        ));
    }
    Ok(())
}

/// Change what a task asks for, or what it needs, before an agent begins it.
pub fn edit(id: &TaskId, edit: TaskEdit, situation: &Situation) -> Result<Change> {
    let board = situation.board;
    let task = board.find(id)?;
    situation.actor.check_may_plan(situation.roles)?;
    for needed in &edit.added_needs {
        check_is_promised(needed, board)?;
        check_can_wait(task, needed, board)?;
    }
    Ok(task.edited(edit)?.into())
}

/// Set how soon a task is wanted.
pub fn prioritise(
    id: &TaskId,
    priority: Priority,
    situation: &Situation,
) -> Result<Change> {
    let task = situation.board.find(id)?;
    situation.actor.check_may_plan(situation.roles)?;
    Ok(task.prioritised(priority)?.into())
}

/// Give a task up. What is beneath it has to be finished or given up before.
pub fn abandon(id: &TaskId, reason: &str, situation: &Situation) -> Result<Change> {
    let task = situation.board.find(id)?;
    situation.actor.check_may_plan(situation.roles)?;
    if task.stage == Stage::Abandoned {
        return fail(format!("{id} was abandoned already."));
    }
    let unfinished = situation.board.unfinished_children(id);
    if !unfinished.is_empty() {
        return fail(format!(
            "{id} has unfinished tasks beneath it: {}. Finish or abandon each of them \
             first.",
            joined(&unfinished)
        ));
    }
    Ok(task.abandoned(reason)?.into())
}

/// Name the branch of a task, and so of everything beneath it.
pub fn name_branch(
    id: &TaskId,
    branch: &BranchName,
    situation: &Situation,
) -> Result<Change> {
    let board = situation.board;
    let task = board.find(id)?;
    situation.actor.check_may_plan(situation.roles)?;
    // Git renames the branch only where work has begun on it. What was accepted there
    // is found by the name of the branch until it is merged.
    if let Some(old) = &task.branch
        && !board.begun_on_branch_of(task).is_empty()
    {
        let is_on_it = |other: &&Task| {
            other.id != *id
                && other.branch == task.branch
                && other.stage != Stage::Abandoned
        };
        let sharing: Vec<_> =
            board.tasks().filter(is_on_it).map(|other| &other.id).collect();
        if !sharing.is_empty() {
            return fail(format!(
                "{old} is the branch of {} too, so it is not renamed.",
                joined(&sharing)
            ));
        }
    }
    Ok(task.with_branch(branch)?.into())
}
