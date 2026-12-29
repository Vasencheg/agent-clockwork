//! Work that is over: the latest part of it, and how much is left out. A project ends
//! far more tasks than it has in work, so they are shown only on request and not all at
//! once.

use std::collections::BTreeSet;

use crate::board::Board;
use crate::names::TaskId;

/// How many goals, or tasks without one, are shown unless a number is asked for.
pub const DEFAULT_COUNT: usize = 20;

/// How work came to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveKind {
    Finished,
    Abandoned,
}

impl ArchiveKind {
    /// Both kinds, in the order they are shown.
    pub const ALL: [ArchiveKind; 2] = [ArchiveKind::Finished, ArchiveKind::Abandoned];

    /// Return the word, which is also the option that shows such work.
    pub fn as_text(self) -> &'static str {
        match self {
            ArchiveKind::Finished => "finished",
            ArchiveKind::Abandoned => "abandoned",
        }
    }
}

/// Which parts of the board are shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardFilter {
    pub has_work: bool,
    pub kinds: Vec<ArchiveKind>,
    /// How many goals of each kind.
    pub latest: usize,
}

/// The latest work that ended in one way.
#[derive(Debug, Clone)]
pub struct Archive {
    pub kind: ArchiveKind,
    pub tasks: Board,
    /// How many goals there are, and how many of them are left out.
    pub goals: usize,
    pub omitted: usize,
}

impl Archive {
    /// Return the `count` goals that ended last, with all their tasks. `order` holds
    /// the IDs of the tasks, the one that moved last first.
    pub fn latest(
        kind: ArchiveKind,
        tasks: &Board,
        order: &[String],
        count: usize,
    ) -> Archive {
        let mut goals: Vec<&TaskId> = tasks
            .tasks()
            .map(|task| &tasks.top_of(task).id)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        goals.sort_by_key(|goal| position_in(order, goal));
        let shown = &goals[..count.min(goals.len())];
        Archive {
            kind,
            tasks: tasks.filtered(|task| shown.contains(&&tasks.top_of(task).id)),
            goals: goals.len(),
            omitted: goals.len() - shown.len(),
        }
    }
}

/// Return the place of a task in `order`. One that is not there comes last.
pub fn position_in(order: &[String], id: &TaskId) -> usize {
    let name = id.to_string();
    order.iter().position(|entry| *entry == name).unwrap_or(order.len())
}
