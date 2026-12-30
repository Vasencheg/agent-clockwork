//! Clear away what the work on a branch leaves after all of it is accepted.
//!
//! Its folder is removed, and the one that all share leaves it. The branch itself is
//! deleted only if the settings ask for it, the engine made it and it has no commits of
//! its own.

use std::path::Path;

use cwk_adapters::settings::Settings;
use cwk_adapters::worktrees;
use cwk_domain::agent_status::AgentStatus;
use cwk_domain::board::Board;
use cwk_domain::event::Event;
use cwk_domain::failure::{Result, fail};
use cwk_domain::names::BranchName;
use cwk_domain::task::Task;
use cwk_domain::worktree::Worktree;

use crate::bookkeeping;
use crate::folders::Folders;

/// Removes folders and empty branches that no task needs any more.
pub struct BranchCleaner<'a> {
    pub root: &'a Path,
    pub settings: &'a Settings,
    pub board: &'a Board,
}

impl BranchCleaner<'_> {
    /// Remove what can be removed, and write it down. The rest is tried again later.
    pub fn remove_finished(&self) -> Result<Vec<Event>> {
        let project = worktrees::project_of(self.root)?;
        // The lock ends with this function: no agent is started in between.
        let _lock = project.lock()?;
        let folders = Folders::find(project)?;
        self.release_finished_branch(&folders)?;
        let mut events = self.remove_folders(&folders)?;
        self.write_down(&events)?;
        // After the folders are written down: a fault here must not hide them.
        let mut deleted = Vec::new();
        let outcome = self.delete_empty_branches(&folders, &mut deleted);
        self.write_down(&deleted)?;
        outcome?;
        events.extend(deleted);
        Ok(events)
    }

    fn write_down(&self, events: &[Event]) -> Result<()> {
        // A folder that stays is tried in every round, and would fill the journal.
        let is_kept = |event: &&Event| !matches!(event, Event::FolderNotRemoved { .. });
        let to_record: Vec<Event> = events.iter().filter(is_kept).cloned().collect();
        bookkeeping::write_down(self.root, &to_record, None)
    }

    /// Take the shared folder off a branch where all work is accepted, so that the
    /// person can open and delete it. An agent that could not be ended still writes
    /// there, so it is waited for.
    fn release_finished_branch(&self, folders: &Folders) -> Result<()> {
        let Some(shared) = folders.shared() else {
            return Ok(());
        };
        let Some(branch) = shared.current_branch() else {
            return Ok(());
        };
        if !shared.changes().is_ok_and(|changes| changes.tracked.is_empty()) {
            return Ok(());
        }
        let is_at_work = |task: &Task| self.status_of(task).is_in_turn();
        if self.board.is_branch_finished(&branch)
            && !self.tasks_on(&branch).any(is_at_work)
        {
            // Where git refuses, the folder stays as it is and is tried again later.
            let _ = shared.leave_branch();
        }
        Ok(())
    }

    /// Remove the folders of branches where all work is accepted.
    fn remove_folders(&self, folders: &Folders) -> Result<Vec<Event>> {
        let base = self.settings.base()?;
        let mut events = Vec::new();
        let max_folders = self.settings.max_folders()?;
        let status_of = |task: &Task| self.status_of(task);
        let pool = folders.pool(self.board, base, max_folders, status_of);
        for occupied in pool.occupied(self.board) {
            let is_kept = occupied.reason_to_keep().is_some();
            let worktree = occupied.worktree;
            if is_kept || !self.board.is_branch_finished(&worktree.branch) {
                continue;
            }
            let folder = worktree.name.clone();
            events.push(match self.remove(folders, &worktree) {
                Ok(()) => Event::FolderRemoved { folder },
                Err(failure) => {
                    Event::FolderNotRemoved { folder, because: failure.because }
                }
            });
        }
        Ok(events)
    }

    /// Remove a folder after the agents that rest there were ended.
    pub fn remove(&self, folders: &Folders, worktree: &Worktree) -> Result<()> {
        for task in self.tasks_on(&worktree.branch).filter(|task| task.has_had_agent())
        {
            if let Err(failure) =
                self.settings.host.stop(&task.id.to_string(), self.root)
            {
                return fail(format!(
                    "{} is not removed, because the agent on {} could not be ended: \
                     {failure}.",
                    worktree.name, task.id
                ));
            }
        }
        folders.remove(&worktree.name)
    }

    /// Delete the branches without work, and add each to `deleted` once it is gone.
    fn delete_empty_branches(
        &self,
        folders: &Folders,
        deleted: &mut Vec<Event>,
    ) -> Result<()> {
        if !self.settings.deletes_empty_branches()? {
            return Ok(());
        }
        let base = self.settings.base()?;
        let project = &folders.project;
        let is_empty = |branch: &BranchName| {
            branch != base
                && self.tasks_on(branch).all(|task| task.steps.is_empty())
                && self.board.is_branch_finished(branch)
        };
        for branch in project.engine_branches()?.into_iter().filter(is_empty) {
            if project.contains(base, &branch)?
                && project.delete_branch(&branch).is_ok()
            {
                deleted.push(Event::BranchDeleted { branch });
            }
        }
        Ok(())
    }

    fn tasks_on(&self, branch: &BranchName) -> impl Iterator<Item = &Task> {
        self.board
            .tasks()
            .filter(move |task| self.board.branch_of(task) == Some(branch))
    }

    fn status_of(&self, task: &Task) -> AgentStatus {
        self.settings.host.status_of(&task.id.to_string(), self.root)
    }
}
