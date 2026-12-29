//! How far a task is, what sort of work it is and how soon it is wanted. A stop is kept
//! apart from the stage, and waiting is worked out from the board.

use crate::failure::{Result, fail};

/// How far the author has taken the task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    New,
    InProgress,
    Fixed,
    Closed,
    Abandoned,
}

impl Stage {
    /// Return the stage that a task file names, or `None`.
    pub fn from_text(word: &str) -> Option<Stage> {
        match word {
            "new" => Some(Stage::New),
            "in-progress" => Some(Stage::InProgress),
            "fixed" => Some(Stage::Fixed),
            "closed" => Some(Stage::Closed),
            "wont-fix" => Some(Stage::Abandoned),
            _ => None,
        }
    }

    /// Return the word for a reader. A task file says `wont-fix` for `abandoned`.
    pub fn as_text(self) -> &'static str {
        match self {
            Stage::New => "new",
            Stage::InProgress => "in-progress",
            Stage::Fixed => "fixed",
            Stage::Closed => "closed",
            Stage::Abandoned => "abandoned",
        }
    }

    /// Return the word in the files of a board.
    pub fn recorded_name(self) -> &'static str {
        match self {
            Stage::Abandoned => "wont-fix",
            _ => self.as_text(),
        }
    }

    /// Return whether the author's work is finished.
    pub fn is_terminal(self) -> bool {
        match self {
            Stage::New | Stage::InProgress => false,
            Stage::Fixed | Stage::Closed | Stage::Abandoned => true,
        }
    }

    /// Return whether neither the author nor a reviewer owes anything more.
    pub fn is_accepted_or_dropped(self) -> bool {
        match self {
            Stage::Closed | Stage::Abandoned => true,
            Stage::New | Stage::InProgress | Stage::Fixed => false,
        }
    }

    /// Return whether other tasks can use what this one delivers.
    pub fn publishes(self) -> bool {
        matches!(self, Stage::Fixed | Stage::Closed)
    }

    /// Refuse a move that skips a stage, or that lacks its report or reason.
    pub fn check_move(self, target: Stage, report: &str, reason: &str) -> Result<()> {
        if self == target {
            return Ok(());
        }
        let (from, to) = (self.as_text(), target.as_text());
        if target == Stage::Fixed && self != Stage::InProgress {
            let advice = if self.is_accepted_or_dropped() {
                "Finished work is not reopened: put new work on the board."
            } else {
                "It has to be started first."
            };
            return fail(format!(
                "{from} → fixed: work is handed over from in-progress. {advice}"
            ));
        }
        if target == Stage::Closed && self != Stage::Fixed {
            return fail(format!(
                "{from} → closed: only finished work can be accepted, and nothing was \
                 handed over."
            ));
        }
        if target == Stage::Abandoned && self == Stage::Closed {
            return fail(format!(
                "{from} → abandoned: accepted work is not given up any more, because \
                 other tasks may be built on it."
            ));
        }
        if target.publishes() && report.trim().is_empty() {
            return fail(format!(
                "{from} → {to} delivers this task's contracts, so it needs a report: \
                 what was done and how it was checked."
            ));
        }
        if target == Stage::Abandoned && reason.trim().is_empty() {
            return fail(format!(
                "{from} → abandoned needs a reason. The tasks waiting for it will be \
                 shown the reason."
            ));
        }
        if self.is_terminal() && !target.is_terminal() && reason.trim().is_empty() {
            return fail(format!(
                "{from} → {to} withdraws what was delivered, so it needs a reason. The \
                 tasks that used it will be shown the reason."
            ));
        }
        Ok(())
    }
}

/// What sort of work this is. The engine treats all alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskKind {
    Task,
    Bugfix,
    Feature,
    Review,
    Doc,
}

impl TaskKind {
    pub const ALL: [TaskKind; 5] = [
        TaskKind::Task,
        TaskKind::Bugfix,
        TaskKind::Feature,
        TaskKind::Review,
        TaskKind::Doc,
    ];

    /// Return the kind that a task file names, or `None`.
    pub fn from_text(word: &str) -> Option<TaskKind> {
        TaskKind::ALL.into_iter().find(|kind| kind.as_text() == word)
    }

    /// Return the word that names it.
    pub fn as_text(self) -> &'static str {
        match self {
            TaskKind::Task => "task",
            TaskKind::Bugfix => "bugfix",
            TaskKind::Feature => "feature",
            TaskKind::Review => "review",
            TaskKind::Doc => "doc",
        }
    }
}

/// How soon the task is wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Urgent,
    High,
    Normal,
    Low,
}

impl Priority {
    pub const ALL: [Priority; 4] =
        [Priority::Urgent, Priority::High, Priority::Normal, Priority::Low];

    /// Return the priority that a task file names, or `None`.
    pub fn from_text(word: &str) -> Option<Priority> {
        Priority::ALL.into_iter().find(|priority| priority.as_text() == word)
    }

    /// Return the word that names it.
    pub fn as_text(self) -> &'static str {
        match self {
            Priority::Urgent => "urgent",
            Priority::High => "high",
            Priority::Normal => "normal",
            Priority::Low => "low",
        }
    }
}
