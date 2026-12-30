//! Carry out in git what is asked for the branch of a task: commit what was done on it,
//! or give it another name. Whether that is allowed was decided before, in
//! `operations`.

use std::path::Path;

use cwk_adapters::git::{self, Checkout};
use cwk_adapters::settings::Settings;
use cwk_adapters::{store, worktrees};
use cwk_domain::board::Board;
use cwk_domain::failure::{Failure, Result, fail};
use cwk_domain::names::{BranchName, TaskId};
use cwk_domain::task::Task;

use crate::folders::Folders;

/// Commit the work on a task, and return the commit. Without `files`, all changed files
/// that git tracks are taken.
pub fn commit(
    root: &Path,
    settings: &Settings,
    id: &TaskId,
    message: &str,
    files: &[&str],
) -> Result<String> {
    let project = worktrees::project_of(root)?;
    // Nothing switches the folder meanwhile.
    let _lock = project.lock()?;
    let folders = Folders::find(project)?;
    let board = store::board(root)?;
    let task = board.find(id)?;
    let checkout = folders.checkout_of(task, &board, settings)?;
    let current = checkout.current_branch();
    let Some(branch) = board.branch_of(task) else {
        return fail(format!(
            "no branch is named for {id}. A role that plans or the person names one; \
             ask for it."
        ));
    };
    if current.as_ref() != Some(branch) {
        let current = current.map(|current| current.to_string());
        return fail(format!(
            "{id} is work for branch {branch}, and {} is on {}. Stop the task and say \
             so.",
            checkout.folder.display(),
            current.as_deref().unwrap_or("no branch")
        ));
    }
    checkout.commit(message, files)
}

/// Refuse a branch that work cannot have.
pub fn check_name(branch: &BranchName, settings: &Settings) -> Result<()> {
    if branch == settings.base()? {
        return fail(format!(
            "{branch} is the branch that work starts from, and gets there only by a \
             merge. Name another one."
        ));
    }
    if !git::is_branch_name(branch) {
        return fail(format!(
            "git does not accept '{branch}' as the name of a branch."
        ));
    }
    Ok(())
}

/// Do in git what naming the branch of a task asks for. A branch that the engine made
/// is renamed. The caller has locked the project.
pub fn apply_name(
    project: &Checkout,
    task: &Task,
    branch: &BranchName,
    board: &Board,
    settings: &Settings,
) -> Result<()> {
    if board.begun_on_branch_of(task).is_empty() {
        return Ok(());
    }
    let base = settings.base()?;
    let id = &task.id;
    let old = board.folder_branch(task, base);
    if old == base {
        return fail(format!(
            "{id} was begun in the project folder, so its work is there. Create another \
             task for work on a branch."
        ));
    }
    if !project.has_branch(old)? {
        // The person renamed it in git, or it is gone. The folder goes with the task
        // that names the branch, and not with one that took it from its goal.
        return match task.branch {
            Some(_) => worktrees::record_new_name(project, old, branch),
            None => Ok(()),
        };
    }
    if task.branch.is_none() {
        return fail(format!(
            "{id} was begun on {old}, so its work is there. Create another task for \
             work on another branch."
        ));
    }
    if !project.is_engine_branch(old) {
        return fail(format!(
            "{old} was not made by the engine, so it is not renamed. Rename it with \
             `git branch -m {old} {branch}`, then name it here."
        ));
    }
    project.rename_branch(old, branch).map_err(|failure| {
        Failure::new(format!("{old} was not renamed to {branch}: {failure}"))
    })?;
    worktrees::record_new_name(project, old, branch)
}
