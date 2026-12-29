//! What a decision changes on a board. Nothing is written before all of it is decided.

use crate::event::Event;
use crate::names::ResourceId;
use crate::proposal::Proposal;
use crate::resource::Resource;
use crate::task::Task;
use crate::task_change::TaskChange;

/// New and changed things to save, and what is told of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Change {
    pub tasks: Vec<Task>,
    pub proposals: Vec<Proposal>,
    pub resources: Vec<Resource>,
    /// Resources that are not declared any more.
    pub undeclared: Vec<ResourceId>,
    pub events: Vec<Event>,
}

impl From<TaskChange> for Change {
    fn from(change: TaskChange) -> Change {
        Change { tasks: vec![change.task], events: change.events, ..Change::default() }
    }
}
