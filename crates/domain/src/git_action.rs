//! What a role needs permission to do with git.
//!
//! These actions change the folder that all agents share, or commits that tasks refer
//! to. Each has advice for an agent that may not do it. Other uses of git are free.

/// Something done with git that a role needs permission for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GitAction {
    Commit,
    Push,
    Pull,
    Merge,
    Rebase,
    Reset,
    Stash,
    /// Git refuses it for a branch that is not merged.
    DeleteBranch,
    ForceDeleteBranch,
}

impl GitAction {
    pub const ALL: [GitAction; 9] = [
        GitAction::Commit,
        GitAction::Push,
        GitAction::Pull,
        GitAction::Merge,
        GitAction::Rebase,
        GitAction::Reset,
        GitAction::Stash,
        GitAction::DeleteBranch,
        GitAction::ForceDeleteBranch,
    ];

    /// Return the action that a role file lists with that word, or `None`.
    pub fn from_text(word: &str) -> Option<GitAction> {
        GitAction::ALL.into_iter().find(|action| action.as_text() == word)
    }

    /// Return what is typed after `git`. A role file lists the same.
    pub fn as_text(self) -> &'static str {
        match self {
            GitAction::Commit => "commit",
            GitAction::Push => "push",
            GitAction::Pull => "pull",
            GitAction::Merge => "merge",
            GitAction::Rebase => "rebase",
            GitAction::Reset => "reset",
            GitAction::Stash => "stash",
            GitAction::DeleteBranch => "branch -d",
            GitAction::ForceDeleteBranch => "branch -D",
        }
    }

    /// Return what an agent without the permission does.
    pub fn advice(self) -> &'static str {
        match self {
            GitAction::Commit => {
                "Record a checkpoint: it commits the step for the task."
            }
            GitAction::Push
            | GitAction::Pull
            | GitAction::Merge
            | GitAction::Rebase => {
                "If the task needs it, ask, or stop the task and say why."
            }
            GitAction::Reset
            | GitAction::Stash
            | GitAction::DeleteBranch
            | GitAction::ForceDeleteBranch => {
                "The checkout and its commits are shared. If something is in the way, \
                 stop the task and say what."
            }
        }
    }
}
