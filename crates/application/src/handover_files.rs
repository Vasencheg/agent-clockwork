//! Look at the folder of a task when it is handed over: which files are there, and what
//! is not committed. Whether that is enough to hand over is decided in
//! `operations/src/delivery.rs`.

use std::path::Path;

use cwk_adapters::git::Checkout;
use cwk_adapters::settings::Settings;
use cwk_adapters::{path_kind, store, worktrees};
use cwk_domain::board::Board;
use cwk_domain::contract::PathKind;
use cwk_domain::failure::{Failure, Result};
use cwk_domain::names::{BranchName, ContractName, TaskId};
use cwk_domain::task::Task;
use cwk_operations::delivery::HandedOverFiles;
use cwk_operations::values::items_of;

use crate::folders::Folders;

/// Read the folder of a task, while nothing switches it.
pub fn read(
    root: &Path,
    settings: &Settings,
    id: &TaskId,
    deliveries: &[(ContractName, String)],
) -> Result<HandedOverFiles> {
    let project = worktrees::project_of(root)?;
    let _lock = project.lock()?;
    let folders = Folders::find(project)?;
    let board = store::board(root)?;
    let task = board.find(id)?;
    let checkout = folders.checkout_of(task, &board, settings)?;
    let on_disk = |path: &str| path_kind::of(&checkout.folder, path);
    let merged_into = branches_with_goal(task, &board, checkout, settings)?;
    if !merged_into.is_empty() {
        let paths = paths_in(task, deliveries, |path| {
            let committed =
                merged_into.iter().find_map(|branch| checkout.path_on(branch, path));
            committed.or_else(|| on_disk(path).filter(|_| checkout.ignores(path)))
        });
        let merged_into = merged_into.into_iter().cloned().collect();
        return Ok(HandedOverFiles {
            paths,
            merged_into,
            ..HandedOverFiles::default()
        });
    }
    let paths = paths_in(task, deliveries, on_disk);
    let is_misplaced = is_elsewhere(checkout, task, &board)
        && (!paths.is_empty() || has_lost_changes(checkout, task, &board));
    Ok(HandedOverFiles {
        uncommitted: uncommitted_of(&folders, checkout, task, &board, &paths)?,
        misplaced: if is_misplaced { misplaced(checkout, task, &board) } else { None },
        paths,
        merged_into: Vec::new(),
    })
}

/// Return the branches that have the work beneath a goal after a merge: those of the
/// goals above it, and the main one. Its own may be gone, and the folder on another.
fn branches_with_goal<'a>(
    task: &Task,
    board: &'a Board,
    checkout: &Checkout,
    settings: &'a Settings,
) -> Result<Vec<&'a BranchName>> {
    if board.is_leaf(&task.id) || !is_elsewhere(checkout, task, board) {
        return Ok(Vec::new());
    }
    let own = match board.branch_of(task) {
        Some(branch) if checkout.has_branch(branch)? => Some(branch),
        _ => None,
    };
    let above = board.ancestors(&task.id);
    let mut branches: Vec<_> =
        above.into_iter().filter_map(|goal| board.branch_of(goal)).collect();
    branches.push(settings.base()?);
    // Goals that share a branch stand next to each other.
    branches.dedup();
    let mut with_goal = Vec::new();
    for branch in branches {
        let has_goal = match own {
            Some(own) => branch != own && checkout.contains(branch, own)?,
            None => checkout.has_branch(branch)?,
        };
        if has_goal {
            with_goal.push(branch);
        }
    }
    Ok(with_goal)
}

/// Return what the paths among the delivered values name. `kind_of` looks one up.
fn paths_in(
    task: &Task,
    deliveries: &[(ContractName, String)],
    kind_of: impl Fn(&str) -> Option<PathKind>,
) -> Vec<(String, PathKind)> {
    let mut paths = Vec::new();
    for contract in &task.provides {
        let given = deliveries.iter().filter(|(name, _)| *name == contract.name);
        for item in given.flat_map(|(_, value)| items_of(value, contract.kind)) {
            if let Some(kind) = kind_of(&item) {
                paths.push((item, kind));
            }
        }
    }
    paths
}

/// Return whether the folder is not on the branch of the task.
fn is_elsewhere(checkout: &Checkout, task: &Task, board: &Board) -> bool {
    checkout.current_branch().as_ref() != board.branch_of(task)
}

/// Return whether changes lie in the folder on a branch that no work has.
///
/// The engine never leaves it so, but an agent that switches the branch does.
fn has_lost_changes(checkout: &Checkout, task: &Task, board: &Board) -> bool {
    let current = checkout.current_branch();
    let is_of_other_work = current.is_some()
        && board.tasks().any(|other| board.branch_of(other) == current.as_ref());
    if !board.is_leaf(&task.id) || is_of_other_work {
        return false;
    }
    checkout.changes().map_or(true, |changes| !changes.all().is_empty())
}

fn misplaced(checkout: &Checkout, task: &Task, board: &Board) -> Option<Failure> {
    let branch = board.branch_of(task)?;
    let current = checkout.current_branch().map(|branch| branch.to_string());
    Some(Failure::new(format!(
        "{} is work for branch {branch}, and {} is on {}, so its files cannot be \
         checked. Ask the person to switch the folder back.",
        task.id,
        checkout.folder.display(),
        current.as_deref().unwrap_or("no branch")
    )))
}

/// Return what `task` has not committed: changed files and new ones.
///
/// In the project folder other new files than the delivered ones may be the person's.
/// What is in a folder on another branch is not of this task. A goal has no files.
fn uncommitted_of(
    folders: &Folders,
    checkout: &Checkout,
    task: &Task,
    board: &Board,
    paths: &[(String, PathKind)],
) -> Result<Vec<String>> {
    if !board.is_leaf(&task.id) || is_elsewhere(checkout, task, board) {
        return Ok(Vec::new());
    }
    let changes = checkout.changes().map_err(|failure| {
        failure.after(&format!(
            "{} is not handed over, because git cannot say what is not committed",
            task.id
        ))
    })?;
    let is_of_person = checkout.folder == folders.project.folder;
    let mut files = if is_of_person { changes.tracked } else { changes.all() };
    let new_files = paths.iter().flat_map(|(path, _)| checkout.new_files_at(path));
    for file in new_files {
        if !files.contains(&file) {
            files.push(file);
        }
    }
    Ok(files)
}
