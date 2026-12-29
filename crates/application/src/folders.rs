//! The folders of the agents as git has them now: which there are, and in what state.
//! Which of them a new task gets is decided in `domain/src/worktree.rs`.

use std::collections::{BTreeMap, BTreeSet};

use cwk_adapters::git::{Checkout, UncommittedChanges};
use cwk_adapters::settings::Settings;
use cwk_adapters::worktrees::{self, AgentFolder};
use cwk_domain::agent_status::AgentStatus;
use cwk_domain::board::Board;
use cwk_domain::failure::Result;
use cwk_domain::names::BranchName;
use cwk_domain::pause::FolderState;
use cwk_domain::task::Task;
use cwk_domain::worktree::{Worktree, WorktreePool};

/// The project folder, which is the person's, and the folders of the agents.
pub struct Folders {
    pub project: Checkout,
    agent_folders: Vec<AgentFolder>,
}

impl Folders {
    /// Ask git which folders there are.
    pub fn find(project: Checkout) -> Result<Folders> {
        let agent_folders = worktrees::folders_of(&project)?;
        Ok(Folders { project, agent_folders })
    }

    /// Return the folder that all branches share, if there is one.
    pub fn shared(&self) -> Option<&Checkout> {
        let mut folders = self.agent_folders.iter();
        folders.find(|folder| folder.branch.is_none()).map(|folder| &folder.checkout)
    }

    /// Return the folders that are for one branch, each with that branch.
    fn of_branches(&self) -> Vec<(&AgentFolder, BranchName)> {
        let mut folders = Vec::new();
        for folder in &self.agent_folders {
            if let Some(recorded) = &folder.branch {
                // The branch may have been renamed in git.
                let branch = if self.project.has_branch(recorded) {
                    recorded.clone()
                } else {
                    folder.checkout.current_branch().unwrap_or(recorded.clone())
                };
                folders.push((folder, branch));
            }
        }
        folders
    }

    /// Return the folder that is on the branch of `task`, so that the work can be seen.
    pub fn checkout_with_branch_of(
        &self,
        task: &Task,
        board: &Board,
    ) -> Option<&Checkout> {
        let branch = board.branch_of(task)?;
        let own = self.of_branches().into_iter().find(|(_, other)| other == branch);
        let checkout = own.map(|(folder, _)| &folder.checkout).or(self.shared())?;
        (checkout.current_branch().as_ref() == Some(branch)).then_some(checkout)
    }

    /// Return the folder that is for the branch of `task`, if there is one.
    pub fn own_checkout_of(
        &self,
        task: &Task,
        board: &Board,
        base: &BranchName,
    ) -> Option<&Checkout> {
        let branch = board.branch_of(task).filter(|branch| *branch != base)?;
        let own = self.of_branches().into_iter().find(|(_, name)| name == branch);
        own.map(|(folder, _)| &folder.checkout)
    }

    /// Return whether the project folder itself is on the branch of `task`: its work
    /// was begun there before agents had a folder.
    pub fn is_begun_in_project(
        &self,
        task: &Task,
        board: &Board,
        base: &BranchName,
    ) -> bool {
        let branch = board.branch_of(task).filter(|branch| *branch != base);
        branch.is_some() && self.project.current_branch().as_ref() == branch
    }

    /// Return the folder that `task` is worked on in, or `None` if it has none.
    fn folder_of(
        &self,
        task: &Task,
        board: &Board,
        settings: &Settings,
    ) -> Result<Option<&Checkout>> {
        let base = settings.base()?;
        let has_folder_for_each = settings.has_folder_for_each_branch;
        if let Some(own) = self.own_checkout_of(task, board, base) {
            return Ok(Some(own));
        }
        if self.is_begun_in_project(task, board, base) {
            return Ok(Some(&self.project));
        }
        let branch = board.branch_of(task);
        Ok(self.shared().filter(|shared| {
            !has_folder_for_each || shared.current_branch().as_ref() == branch
        }))
    }

    /// Return the folder that `task` is worked on in, or that of the project.
    pub fn checkout_of(
        &self,
        task: &Task,
        board: &Board,
        settings: &Settings,
    ) -> Result<&Checkout> {
        Ok(self.folder_of(task, board, settings)?.unwrap_or(&self.project))
    }

    /// Return what is not committed of the work on `task`. Changes in a folder that is
    /// on another branch now, or on none, are not part of it.
    pub fn changes_of(
        &self,
        task: &Task,
        board: &Board,
        settings: &Settings,
    ) -> Result<UncommittedChanges> {
        let is_on_branch = |folder: &&Checkout| {
            folder.current_branch().as_ref() == board.branch_of(task)
        };
        let folder = self.folder_of(task, board, settings)?.filter(is_on_branch);
        folder.map_or(Ok(UncommittedChanges::default()), Checkout::changes)
    }

    /// Remove the folder of that name.
    pub fn remove(&self, name: &str) -> Result<()> {
        match self.agent_folders.iter().find(|folder| folder.name == name) {
            Some(folder) => worktrees::remove(&self.project, folder),
            None => Ok(()),
        }
    }

    /// Return the state of the folder that all agents share, if git can read it.
    pub fn shared_state(&self, base: &BranchName) -> Option<FolderState> {
        state_of(self.shared()?, base)
    }

    /// Return the state of the folder that `task` is worked on in, if git can read it.
    pub fn state_for(
        &self,
        task: &Task,
        board: &Board,
        base: &BranchName,
        has_folder_for_each: bool,
    ) -> Option<FolderState> {
        let of_project = state_of(&self.project, base)?;
        let of_shared = self.shared_state(base);
        let branch = board.branch_of(task);
        let mut known: BTreeMap<Option<BranchName>, Option<FolderState>> =
            BTreeMap::new();
        for (folder, branch) in self.of_branches() {
            known.insert(Some(branch), state_of(&folder.checkout, base));
        }
        // Work that was begun in the project folder before agents had one.
        if of_project.branch.is_some() {
            known.entry(of_project.branch.clone()).or_insert(Some(of_project.clone()));
        }
        if has_folder_for_each
            && let Some(state) = &of_shared
            && state.branch.is_some()
        {
            known.entry(state.branch.clone()).or_insert(Some(state.clone()));
        }
        if let Some(state) = known.remove(&branch.cloned()) {
            return state;
        }
        if self.shared().is_some() && !has_folder_for_each {
            return of_shared;
        }
        // All else in the project folder is the person's.
        Some(FolderState { changed: Vec::new(), ..of_project })
    }

    /// Return the folders that are for one branch, and how many there may be.
    pub fn pool(
        &self,
        board: &Board,
        base: &BranchName,
        max_folders: u64,
        status_of: impl Fn(&Task) -> AgentStatus,
    ) -> WorktreePool {
        WorktreePool {
            base: base.clone(),
            limit: max_folders.try_into().unwrap_or(usize::MAX),
            worktrees: self.worktrees(board, status_of),
            assigned_branches: BTreeSet::new(),
        }
    }

    /// Return the folders that are for one branch, with what is in them. `status_of`
    /// gives the state of the agent on a task.
    fn worktrees(
        &self,
        board: &Board,
        status_of: impl Fn(&Task) -> AgentStatus,
    ) -> Vec<Worktree> {
        let mut worktrees = Vec::new();
        for (folder, branch) in self.of_branches() {
            let busy = board
                .tasks()
                .filter(|task| {
                    board.branch_of(task) == Some(&branch) && task.has_had_agent()
                })
                .filter(|task| !task.stage.is_accepted_or_dropped())
                .map(|task| (task, status_of(task)))
                .find(|(task, agent)| !board.may_end_agent(task, agent));
            let changes = folder.checkout.changes();
            worktrees.push(Worktree {
                name: folder.name.clone(),
                is_changed: changes.ok().map(|files| !files.all().is_empty()),
                has_loose_commits: folder.checkout.has_loose_commits(),
                has_submodules: folder.checkout.has_submodules(),
                agent: busy.map(|(_, agent)| agent),
                branch,
            });
        }
        worktrees
    }
}

fn state_of(checkout: &Checkout, base: &BranchName) -> Option<FolderState> {
    Some(FolderState {
        changed: checkout.changes().ok()?.all(),
        branch: checkout.current_branch(),
        base: base.clone(),
    })
}
