//! What the work on a task changes, without a switch of any folder.
//!
//! The branch of the task, as it left the main one, is compared with how it is now.
//! Where the folder of the agents is on it, that includes what is not committed. Git
//! itself prints the changes, with the colours and the pager that the person has set.

use std::collections::BTreeSet;
use std::path::Path;

use cwk_adapters::git::Checkout;
use cwk_adapters::settings::Settings;
use cwk_adapters::{store, worktrees};
use cwk_domain::board::Board;
use cwk_domain::failure::Result;
use cwk_domain::names::{BranchName, TaskId};
use cwk_domain::stage::Stage;
use cwk_domain::task::Task;

use crate::folders::Folders;

/// What a branch has that the main one had not when it left it.
pub struct BranchChanges {
    pub branch: BranchName,
    /// The commit where the branch left the main one.
    start: String,
    /// The folder that is on the branch, or else the project.
    folder: Checkout,
    has_own_folder: bool,
    /// New files that are not committed. Git does not print what is in them.
    pub new_files: Vec<String>,
    /// Other work on the branch, whose changes are among these.
    pub shared_with: Vec<Task>,
}

/// The changes of a task, or why there are none to show.
pub struct TaskDiff {
    pub changes: std::result::Result<BranchChanges, String>,
    /// Parts of the goal are on these branches, and their changes are not shown.
    pub other_branches: BTreeSet<BranchName>,
}

/// Find the changes of a task in git.
pub fn read(root: &Path, id: &TaskId) -> Result<TaskDiff> {
    let board = store::board(root)?;
    let task = board.find(id)?;
    let settings = Settings::read(root)?;
    let base = settings.base()?;
    let Some(branch) = board.branch_of(task).filter(|branch| *branch != base) else {
        let because = format!("{id} has no branch, so its changes are not known.");
        return Ok(TaskDiff { changes: Err(because), other_branches: BTreeSet::new() });
    };
    let parts = board.descendants(id);
    let started = parts.iter().filter(|part| part.has_had_agent());
    let others = started.filter_map(|part| board.branch_of(part));
    let other_branches: BTreeSet<BranchName> =
        others.filter(|other| *other != branch).cloned().collect();
    let changes = changes_of(root, task, branch, base, &board)?;
    Ok(TaskDiff { changes, other_branches })
}

fn changes_of(
    root: &Path,
    task: &Task,
    branch: &BranchName,
    base: &BranchName,
    board: &Board,
) -> Result<std::result::Result<BranchChanges, String>> {
    let folders = Folders::find(worktrees::project_of(root)?)?;
    let project = &folders.project;
    let merged = || merged_commits(task, branch, base, board, project);
    if !project.has_branch(branch)? {
        return Ok(Err(merged()?.unwrap_or_else(|| {
            format!(
                "{branch} is not in git, and no commit of {} is in {base}. Its work has \
                 not begun, was merged as another commit, or was given up.",
                task.id
            )
        })));
    }
    let start = project.fork_point(base, branch)?;
    let own_folder = folders.checkout_with_branch_of(task, board);
    let new_files = match own_folder {
        Some(folder) => folder.changes()?.new,
        None => Vec::new(),
    };
    let changes = BranchChanges {
        branch: branch.clone(),
        start,
        folder: own_folder.unwrap_or(project).clone(),
        has_own_folder: own_folder.is_some(),
        new_files,
        shared_with: other_work_on(task, branch, board),
    };
    if changes.new_files.is_empty()
        && !changes.folder.has_difference(&changes.start, changes.compared())
    {
        return Ok(Err(merged()?.unwrap_or_else(|| {
            format!("{branch} has no changes: nothing in it differs from {base}.")
        })));
    }
    Ok(Ok(changes))
}

/// Return the other work on the branch that is not a part of the task.
fn other_work_on(task: &Task, branch: &BranchName, board: &Board) -> Vec<Task> {
    let own = board.tree(&task.id);
    let other_work = board.tasks().filter(|other| {
        !own.contains(&other.id)
            && board.is_leaf(&other.id)
            && other.has_had_agent()
            && board.branch_of(other) == Some(branch)
    });
    other_work.cloned().collect()
}

/// Return how to see work that is in the main branch, or `None` if it is not there.
fn merged_commits(
    task: &Task,
    branch: &BranchName,
    base: &BranchName,
    board: &Board,
    project: &Checkout,
) -> Result<Option<String>> {
    let mut parts = vec![task];
    parts.extend(board.descendants(&task.id));
    parts.retain(|part| {
        part.stage != Stage::Abandoned && board.branch_of(part) == Some(branch)
    });
    let steps = parts.iter().flat_map(|part| &part.steps);
    let commits: Vec<&str> = steps.map(|step| step.commit.as_str()).collect();
    if commits.is_empty() {
        return Ok(None);
    }
    for commit in &commits {
        if !project.has_commit(base, commit)? {
            return Ok(None);
        }
    }
    Ok(Some(format!(
        "the work is in {base} already. See its commits with `git show {}`.",
        commits.join(" ")
    )))
}

impl BranchChanges {
    /// Return the branch to compare, or `None` for the files as they are in the folder.
    fn compared(&self) -> Option<&BranchName> {
        if self.has_own_folder { None } else { Some(&self.branch) }
    }

    /// Have git print the changes, or only the names of the files.
    pub fn print(&self, only_names: bool) -> Result<()> {
        self.folder.print_difference(&self.start, self.compared(), only_names)
    }
}
