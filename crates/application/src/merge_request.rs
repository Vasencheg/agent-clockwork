//! Work out what the person agrees to when a branch is to be merged.
//!
//! The question names one commit of the branch. If the branch moves on after the
//! answer, the consent no longer fits, and the person is asked again.

use std::path::Path;

use cwk_adapters::git::Checkout;
use cwk_adapters::settings::Settings;
use cwk_adapters::{store, worktrees};
use cwk_domain::board::Board;
use cwk_domain::failure::{Result, fail};
use cwk_domain::names::{BranchName, TaskId};
use cwk_domain::question::MergeRequest;
use cwk_domain::task::Task;

use crate::folders::Folders;

/// What the person is asked to agree to, and what they should know before.
pub struct MergeCheck {
    pub request: MergeRequest,
    /// Files that git does not track, so a merge does not take them.
    pub new_files: Vec<String>,
    /// Work on the branch that is not handed over, by ID and title.
    pub unfinished: Vec<String>,
}

/// Return what merging the branch of a task means now, or why it is not ready for it.
pub fn check(root: &Path, id: &TaskId) -> Result<MergeCheck> {
    let board = store::board(root)?;
    let task = board.find(id)?;
    let settings = Settings::read(root)?;
    let base = settings.base()?;
    let folders = Folders::find(worktrees::project_of(root)?)?;
    let changes = folders.changes_of(task, &board, &settings)?;
    if !changes.tracked.is_empty() {
        return fail(format!(
            "{} is not committed, so it would not be merged. Commit it first.",
            changes.tracked.join(", ")
        ));
    }
    let request = request_of(task, &board, base, &folders.project)?;
    let unfinished = board.other_unfinished_work(&request.branch, id).into_iter();
    let unfinished = unfinished.map(|task| format!("{} {}", task.id, task.title));
    Ok(MergeCheck { unfinished: unfinished.collect(), request, new_files: changes.new })
}

/// Return what merging the branch of a task means now, or why it cannot be merged.
pub fn request_of(
    task: &Task,
    board: &Board,
    base: &BranchName,
    project: &Checkout,
) -> Result<MergeRequest> {
    let Some(branch) = board.branch_of(task).filter(|branch| *branch != base) else {
        return fail(format!("{} has no branch of its own to merge.", task.id));
    };
    let Some(commit) = project.commit_of(branch)? else {
        return fail(format!(
            "there is no branch {branch} in git, so nothing to merge."
        ));
    };
    if project.contains(base, branch)? {
        return fail(format!(
            "all that {branch} has is in {base} already, so nothing to merge."
        ));
    }
    if !project.contains(branch, base)? {
        return fail(format!(
            "{base} has commits that {branch} does not have. Merge {base} into \
             {branch}, check them together and ask again."
        ));
    }
    Ok(MergeRequest { branch: branch.clone(), commit, base: base.clone() })
}
