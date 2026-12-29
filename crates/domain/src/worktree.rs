//! The folders that the engine makes for agents: which branch gets which, and what
//! keeps each of them.
//!
//! A folder is named after its branch, so work that comes back is done at the same
//! place. It goes when all work on the branch is accepted, or earlier, if another
//! branch needs the room and nothing keeps it.

use std::collections::BTreeSet;

use crate::agent_status::AgentStatus;
use crate::board::Board;
use crate::digest::digest_of;
use crate::names::{BranchName, TaskId};
use crate::stage::Stage;
use crate::task::Task;

/// A folder that was made for one branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub name: String,
    /// The branch it was given to. The agent may have it on another one for a while.
    pub branch: BranchName,
    /// Whether files are not committed, or `None` if git cannot read the folder.
    pub is_changed: Option<bool>,
    /// Whether it has commits that would be lost, because they are on no branch.
    pub has_loose_commits: bool,
    /// Whether it has repositories of its own, whose commits may be nowhere else.
    pub has_submodules: bool,
    /// An agent there that may not be ended, though its task is handed over.
    pub agent: Option<AgentStatus>,
}

impl Board {
    /// Return whether the agent on `task` may be ended to remove its folder. One that
    /// is not known to have finished may still write there. The planner of a goal in
    /// progress will be needed.
    pub fn may_end_agent(&self, task: &Task, agent: &AgentStatus) -> bool {
        match agent {
            AgentStatus::Idle { .. } => {
                self.is_leaf(&task.id) || task.stage != Stage::InProgress
            }
            AgentStatus::Exited { .. }
            | AgentStatus::NotStarted
            | AgentStatus::Untracked { .. }
            | AgentStatus::Faulted { .. } => true,
            AgentStatus::Starting
            | AgentStatus::Working { .. }
            | AgentStatus::Blocked { .. }
            | AgentStatus::Unreported { .. }
            | AgentStatus::Unreachable { .. } => false,
        }
    }

    /// Return the tasks on that branch that were begun and are not handed over.
    fn unfinished_on(&self, branch: &BranchName, base: &BranchName) -> Vec<TaskId> {
        let is_on_it = |task: &&Task| {
            self.folder_branch(task, base) == branch
                && !task.stage.is_terminal()
                && (task.stage != Stage::New || task.has_had_agent())
                // A goal waits for the work beneath it, and that may need the folder.
                && !self.has_unfinished_children(&task.id)
        };
        self.tasks().filter(is_on_it).map(|task| task.id.clone()).collect()
    }
}

/// A folder and the tasks that keep it. Without them, what is in it may.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OccupiedWorktree {
    pub worktree: Worktree,
    pub tasks: Vec<TaskId>,
}

impl OccupiedWorktree {
    /// Return whether no task will free the folder, so that the person has to.
    fn is_freed_by_person(&self) -> bool {
        let agent = self.worktree.agent.as_ref();
        let is_at_work = agent.is_some_and(AgentStatus::is_busy);
        self.reason_to_keep().is_some() && self.tasks.is_empty() && !is_at_work
    }

    /// Return why the folder cannot be removed, or `None` when it can.
    pub fn reason_to_keep(&self) -> Option<String> {
        if !self.tasks.is_empty() {
            let tasks: Vec<String> =
                self.tasks.iter().map(ToString::to_string).collect();
            return Some(tasks.join(", "));
        }
        let worktree = &self.worktree;
        let reason = match &worktree.agent {
            Some(agent) if agent.is_busy() => "an agent at work",
            Some(agent) if agent.is_idle() => "the planner of a goal in progress",
            Some(_) => "an agent that waits for input or does not answer",
            None if worktree.is_changed.is_none() => "git cannot read it",
            None if worktree.is_changed == Some(true) => "files that are not committed",
            None if worktree.has_loose_commits => "commits that are on no branch",
            None if worktree.has_submodules => "submodules, so remove it by hand",
            None => return None,
        };
        Some(reason.to_string())
    }
}

/// Return why a task gets no folder, and what allows more.
pub fn no_folder_text(occupied: &[OccupiedWorktree]) -> String {
    format!(
        "no folder is free. {}. `max_folders` in the settings allows more.",
        keepers_text(occupied)
    )
}

/// Return each folder with what keeps it, as one text.
pub fn keepers_text(occupied: &[OccupiedWorktree]) -> String {
    let texts: Vec<String> = occupied
        .iter()
        .map(|occupied| {
            let keeper = occupied.reason_to_keep();
            let keeper = keeper.as_deref().unwrap_or("a task that starts first");
            format!("{}: {keeper}", occupied.worktree.name)
        })
        .collect();
    texts.join("; ")
}

/// Return whether no task will free one of these folders, so that the person has to.
pub fn are_freed_by_person(occupied: &[OccupiedWorktree]) -> bool {
    occupied.iter().all(OccupiedWorktree::is_freed_by_person)
}

/// Where a branch can be worked on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorktreePlace {
    /// The folder that is on this branch.
    Existing(Worktree),
    /// One more may be made.
    New,
    /// One may be made after one of these is removed. No task needs them now.
    Instead(Vec<Worktree>),
    /// No folder is free, and no more may be made.
    NoneFree(Vec<OccupiedWorktree>),
}

/// The folders of the agents, and how many there may be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreePool {
    /// The main branch. Work on it gets no folder.
    pub base: BranchName,
    pub limit: usize,
    pub worktrees: Vec<Worktree>,
    /// Branches that were given a folder and whose work has not begun yet.
    pub assigned_branches: BTreeSet<BranchName>,
}

impl WorktreePool {
    /// Return where `task` can be worked on, or `None` for work without a branch.
    pub fn place_for(&self, task: &Task, board: &Board) -> Option<WorktreePlace> {
        let branch = board.folder_branch(task, &self.base);
        if *branch == self.base {
            return None;
        }
        if let Some(own) =
            self.worktrees.iter().find(|worktree| worktree.branch == *branch)
        {
            return Some(WorktreePlace::Existing(own.clone()));
        }
        if self.worktrees.len() < self.limit {
            return Some(WorktreePlace::New);
        }
        let occupied = self.occupied(board);
        let is_spare = |occupied: &&OccupiedWorktree| {
            occupied.reason_to_keep().is_none()
                && !self.assigned_branches.contains(&occupied.worktree.branch)
        };
        let spare: Vec<Worktree> = occupied
            .iter()
            .filter(is_spare)
            .map(|folder| folder.worktree.clone())
            .collect();
        Some(if spare.is_empty() {
            WorktreePlace::NoneFree(occupied)
        } else {
            WorktreePlace::Instead(spare)
        })
    }

    /// Return the other tasks that are worked on now on the branch of `task`. Those
    /// that are `released` have paused.
    pub fn other_tasks_on_branch(
        &self,
        task: &Task,
        board: &Board,
        released: &BTreeSet<TaskId>,
    ) -> Vec<TaskId> {
        let branch = board.folder_branch(task, &self.base);
        let mut others = board.started();
        others.retain(|other| {
            other.id != task.id
                && !released.contains(&other.id)
                && board.folder_branch(other, &self.base) == branch
        });
        others.into_iter().map(|other| other.id.clone()).collect()
    }

    /// Return each folder with the tasks that keep it.
    pub fn occupied(&self, board: &Board) -> Vec<OccupiedWorktree> {
        let occupied = self.worktrees.iter().map(|worktree| OccupiedWorktree {
            tasks: board.unfinished_on(&worktree.branch, &self.base),
            worktree: worktree.clone(),
        });
        occupied.collect()
    }

    /// Count the folder for `task` as given to it, although it is not made yet.
    pub fn assign(&mut self, task: &Task, board: &Board) {
        let branch = board.folder_branch(task, &self.base).clone();
        match self.place_for(task, board) {
            None | Some(WorktreePlace::NoneFree(_)) => return,
            Some(WorktreePlace::Existing(_)) => {}
            Some(place) => {
                if let WorktreePlace::Instead(spare) = place {
                    self.worktrees.retain(|worktree| Some(worktree) != spare.first());
                }
                self.worktrees.push(Worktree {
                    name: folder_name(&branch, false),
                    branch: branch.clone(),
                    is_changed: Some(false),
                    has_loose_commits: false,
                    has_submodules: false,
                    agent: None,
                });
            }
        }
        self.assigned_branches.insert(branch);
    }
}

/// The longest name of a folder that is made from the name of a branch.
const MAX_NAME_LENGTH: usize = 40;

/// Return the name of the folder for a branch: `feat-door` for `feat/door`.
///
/// A name that was cut, or that another branch has already, gets a mark of its own.
pub fn folder_name(branch: &BranchName, is_taken: bool) -> String {
    let branch = branch.to_string();
    let is_kept =
        |character: char| character.is_alphanumeric() || "_.".contains(character);
    let words =
        branch.split(|character| !is_kept(character)).filter(|word| !word.is_empty());
    let name = words.collect::<Vec<_>>().join("-");
    let name = match name.trim_matches(['-', '.']) {
        "" => "branch",
        name => name,
    };
    if name.chars().count() <= MAX_NAME_LENGTH && !is_taken {
        return name.to_string();
    }
    let start: String = name.chars().take(MAX_NAME_LENGTH - 5).collect();
    let mark: String = digest_of(&branch).chars().take(4).collect();
    format!("{}-{mark}", start.trim_end_matches(['-', '.']))
}
