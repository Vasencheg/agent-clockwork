//! Give a task the folder that its agent works in, and put it on the branch of the
//! task.
//!
//! Either all agents share one folder, or each branch has one of its own. The project
//! folder is the person's, and no agent is started there.

use std::path::Path;

use cwk_adapters::folder_settings::FolderSettings;
use cwk_adapters::git::Checkout;
use cwk_adapters::settings::Settings;
use cwk_adapters::worktrees;
use cwk_domain::board::Board;
use cwk_domain::branch_blocker::BranchBlocker;
use cwk_domain::failure::{Result, fail};
use cwk_domain::names::BranchName;
use cwk_domain::task::Task;
use cwk_domain::worktree::{Worktree, WorktreePlace, no_folder_text};

use crate::branch_cleaner::BranchCleaner;
use crate::folders::Folders;

/// Finds or makes the folders for the tasks of one board. The lock on the project
/// folder is held meanwhile.
pub struct FolderAllocator<'a> {
    pub root: &'a Path,
    pub settings: &'a Settings,
    pub board: &'a Board,
    pub folders: &'a Folders,
}

impl FolderAllocator<'_> {
    /// Return the folder for `task`, on its branch, and the new files that came along.
    pub fn prepare(&self, task: &Task) -> Result<(Checkout, Vec<String>)> {
        let checkout = self.allocate(task)?;
        let new_files = self.switch_to_branch_of(&checkout, task)?;
        Ok((checkout, new_files))
    }

    /// Return where the planner of a goal reads the work beneath it. That work may be
    /// using the folder, so its branch stays.
    pub fn folder_of_planner(&self, goal: &Task) -> Result<Checkout> {
        let base = self.settings.base()?;
        match self.folders.own_checkout_of(goal, self.board, base) {
            Some(own) => Ok(own.clone()),
            None => self.shared_folder(),
        }
    }

    /// Return the folder that all agents share, made if there is none.
    fn shared_folder(&self) -> Result<Checkout> {
        match self.folders.shared() {
            Some(shared) => Ok(shared.clone()),
            None => self.make(None),
        }
    }

    fn make(&self, branch: Option<&BranchName>) -> Result<Checkout> {
        let (project, base) = (&self.folders.project, self.settings.base()?);
        let settings = FolderSettings::read(self.root)?;
        worktrees::forget_missing(project, &settings)?;
        worktrees::make(project, base, branch, &settings)
    }

    fn allocate(&self, task: &Task) -> Result<Checkout> {
        let (board, base) = (self.board, self.settings.base()?);
        let branch = board.folder_branch(task, base);
        if self.folders.is_begun_in_project(task, board, base) {
            return fail(format!(
                "{branch} is open in the project folder, which is yours. Commit what is \
                 there, then type `git switch {base}`."
            ));
        }
        if !self.settings.has_folder_for_each_branch {
            let Some(own) = self.folders.own_checkout_of(task, board, base) else {
                return self.shared_folder();
            };
            let folder = own.folder.display();
            return fail(format!(
                "its branch is open in {folder}, made when each branch had a folder. \
                 Commit what is there, then type `git worktree remove {folder}`."
            ));
        }
        let host = self.settings.host;
        let status_of = |task: &Task| host.status_of(&task.id.to_string(), self.root);
        let max_folders = self.settings.max_folders()?;
        let pool = self.folders.pool(board, base, max_folders, status_of);
        match pool.place_for(task, board) {
            None => {
                let goal = board.goal_to_name(task).clone();
                Err(BranchBlocker::Missing { goal }.as_failure())
            }
            Some(WorktreePlace::Existing(_)) => self.folder_of_planner(task),
            Some(WorktreePlace::New) => self.make(Some(branch)),
            Some(WorktreePlace::Instead(spare)) => {
                self.remove_one(&spare)?;
                self.make(Some(branch))
            }
            Some(WorktreePlace::NoneFree(occupied)) => fail(no_folder_text(&occupied)),
        }
    }

    /// Remove the first of these folders that can be removed.
    fn remove_one(&self, spare: &[Worktree]) -> Result<()> {
        let FolderAllocator { root, settings, board, folders } = *self;
        let cleaner = BranchCleaner { root, settings, board };
        let mut outcome = Ok(());
        for worktree in spare {
            outcome = cleaner.remove(folders, worktree);
            if outcome.is_ok() {
                break;
            }
        }
        outcome
    }

    /// Put a folder on the branch of `task`, which is made if it is new. Changes in
    /// files that git tracks are never taken to another branch.
    fn switch_to_branch_of(
        &self,
        checkout: &Checkout,
        task: &Task,
    ) -> Result<Vec<String>> {
        let base = self.settings.base()?;
        let branch = self.board.folder_branch(task, base);
        if checkout.current_branch().as_ref() == Some(branch) {
            return Ok(Vec::new());
        }
        let changes = checkout.changes()?;
        if !changes.tracked.is_empty() {
            return fail(format!(
                "{} is not switched to {branch}, because it has changes that are not \
                 committed: {}. Commit them or take them away.",
                checkout.folder.display(),
                changes.tracked.join(", ")
            ));
        }
        if checkout.has_branch(branch)? {
            checkout.switch(branch)?;
        } else {
            checkout.make_branch(branch, base)?;
        }
        Ok(changes.new)
    }
}
