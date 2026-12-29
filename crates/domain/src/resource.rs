//! Things there is only a few of: a bench, a licence, a heavy build. Who holds them now
//! follows from the tasks that are worked on.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::agent_status::AgentStatuses;
use crate::board::Board;
use crate::names::{ResourceId, TaskId};
use crate::stage::Stage;

/// Something that only so many tasks can have at once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    pub id: ResourceId,
    pub capacity: u64,
    /// What it is and how to reach it, for the agent whose task takes it.
    pub description: String,
    /// Whether all projects on this machine share it.
    pub is_of_machine: bool,
}

/// All that a task on this board can take.
pub type ResourceMap = BTreeMap<ResourceId, Resource>;

/// Who holds a resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holder {
    Task {
        task: TaskId,
        /// The project it belongs to, if that is another one.
        project: Option<String>,
        /// Whether the folder of that project is gone.
        is_lost: bool,
    },
    /// The person, and what for. The text can be empty.
    Person(String),
}

impl Holder {
    /// Return whether no task will ever free what this holder has.
    pub fn is_freed_by_person(&self) -> bool {
        matches!(self, Holder::Person(_) | Holder::Task { is_lost: true, .. })
    }
}

impl fmt::Display for Holder {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Holder::Person(note) if note.is_empty() => out.write_str("the person"),
            Holder::Person(note) => write!(out, "the person ({note})"),
            Holder::Task { task, project, is_lost } => {
                write!(out, "{task}")?;
                if let Some(project) = project {
                    write!(out, " in {project}")?;
                }
                if *is_lost { out.write_str(", whose folder is gone") } else { Ok(()) }
            }
        }
    }
}

/// Return the holders as one text.
pub fn as_list(holders: &[Holder]) -> String {
    let holders: Vec<String> = holders.iter().map(ToString::to_string).collect();
    holders.join(", ")
}

/// What one task holds on this machine, told to the other projects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    pub task: TaskId,
    pub resources: Vec<ResourceId>,
    pub takes_slot: bool,
}

/// What others than the tasks of this board hold.
#[derive(Debug, Clone, Default)]
pub struct ExternalUsage {
    pub holders: BTreeMap<ResourceId, Vec<Holder>>,
    /// The slots that tasks of other projects take.
    pub slots: u64,
    /// How many slots all projects have together. `None` sets no limit.
    pub slot_limit: Option<u64>,
}

impl Board {
    /// Return the tasks of this board that have the resource now.
    pub fn tasks_holding(&self, resource: &ResourceId) -> Vec<&TaskId> {
        let mut holding = self.started();
        holding.retain(|task| task.resources.contains(resource));
        holding.into_iter().map(|task| &task.id).collect()
    }

    /// Return everyone who holds the resource now, the tasks of this board first.
    pub fn holders(
        &self,
        resource: &ResourceId,
        external_usage: &ExternalUsage,
    ) -> Vec<Holder> {
        let own = self.tasks_holding(resource).into_iter().map(|task| Holder::Task {
            task: task.clone(),
            project: None,
            is_lost: false,
        });
        own.chain(external_usage.holders.get(resource).into_iter().flatten().cloned())
            .collect()
    }

    /// Return how much of the resource is free. There is none where its number was cut.
    pub fn free_capacity(
        &self,
        resource: &Resource,
        external_usage: &ExternalUsage,
    ) -> u64 {
        let taken = self.holders(&resource.id, external_usage).len();
        resource.capacity.saturating_sub(taken.try_into().unwrap_or(u64::MAX))
    }

    /// Return this board with each new task in progress that has an agent at work: one
    /// that was answered or lifted in the middle of a turn still holds what it takes.
    pub fn with_live_tasks(&self, agents: &AgentStatuses) -> Board {
        let mut tasks: Vec<_> = self.tasks().cloned().collect();
        for task in &mut tasks {
            if task.stage == Stage::New && agents.contains_key(&task.id) {
                task.stage = Stage::InProgress;
            }
        }
        Board::new(tasks)
    }

    /// Return what the tasks of this board hold on the machine.
    ///
    /// `released` are paused and take no slot. One that is `returning` has its answer
    /// and an agent that rests: it keeps its resources until that agent goes on.
    pub fn claims(
        &self,
        released: &BTreeSet<TaskId>,
        returning: &BTreeSet<TaskId>,
    ) -> Vec<Claim> {
        let mut claims = Vec::new();
        for task in self.started() {
            claims.push(Claim {
                task: task.id.clone(),
                resources: task.resources.clone(),
                takes_slot: !released.contains(&task.id),
            });
        }
        let known: BTreeSet<TaskId> =
            claims.iter().map(|claim| claim.task.clone()).collect();
        for task in self.tasks().filter(|task| returning.contains(&task.id)) {
            if !known.contains(&task.id) && !task.resources.is_empty() {
                claims.push(Claim {
                    task: task.id.clone(),
                    resources: task.resources.clone(),
                    takes_slot: false,
                });
            }
        }
        claims
    }
}
