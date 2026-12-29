//! Which tasks can start now, and what each of the others waits for.
//!
//! Nothing is started here, so that `cwk motor next` can show the same plan that a
//! motor carries out.

use std::collections::{BTreeMap, BTreeSet};

use crate::board::Board;
use crate::branch_blocker::BranchBlocker;
use crate::failure::Failure;
use crate::names::{BranchName, ResourceId, RoleName, TaskId};
use crate::queue_order::QueueEntry;
use crate::readiness::Readiness;
use crate::resource::{ExternalUsage, Holder, ResourceMap};
use crate::stage::Stage;
use crate::task::Task;
use crate::worktree::{OccupiedWorktree, WorktreePlace, WorktreePool};

/// What the plan is made from.
pub struct StartConditions<'a> {
    /// The board, with each new task whose agent works as one in progress.
    pub board: &'a Board,
    pub declared: &'a ResourceMap,
    /// How many agents the motor may run at once.
    pub slots: u64,
    pub external_usage: &'a ExternalUsage,
    /// The folders of the agents, or `None` where all share one.
    pub worktree_pool: Option<WorktreePool>,
    /// Tasks that go on where they stopped. They come first.
    pub resuming: BTreeSet<TaskId>,
    /// New tasks that the agent in the room has yet to plan.
    pub in_room: BTreeSet<TaskId>,
    /// Paused tasks that take no slot.
    pub released: BTreeSet<TaskId>,
    pub blockers: &'a BTreeMap<TaskId, BranchBlocker>,
    /// Roles that no agent can work in, and why.
    pub role_faults: BTreeMap<RoleName, Failure>,
}

/// A task that waits for a resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceWait {
    pub task: TaskId,
    pub resource: ResourceId,
    /// Who has it. Empty if a task gets it that starts first.
    pub held_by: Vec<Holder>,
    /// Whether the name is not declared any more.
    pub is_undeclared: bool,
}

impl ResourceWait {
    /// Return whether the task waits for good unless the person does something.
    pub fn needs_person(&self) -> bool {
        self.is_undeclared || self.held_by.iter().any(Holder::is_freed_by_person)
    }
}

/// A task that waits for a folder, and what keeps each of those there are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeWait {
    pub task: TaskId,
    pub occupied: Vec<OccupiedWorktree>,
}

/// The tasks that are ready: those that start now, and those that wait.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StartPlan {
    pub starting: Vec<TaskId>,
    pub resource_waits: Vec<ResourceWait>,
    /// Those that wait for their turn.
    pub deferred: Vec<QueueEntry>,
    pub worktree_waits: Vec<WorktreeWait>,
    pub branch_blockers: Vec<(TaskId, BranchBlocker)>,
    /// Those whose role cannot work, and why.
    pub role_faults: Vec<(TaskId, Failure)>,
    /// Whether the turn does not come because of other projects on this machine.
    pub is_machine_full: bool,
}

impl StartPlan {
    /// Choose what starts now. A task that waits for a resource, a folder or a merge, or
    /// whose role cannot work, lets those behind it go first.
    pub fn new(conditions: StartConditions) -> StartPlan {
        let mut remaining = Remaining::new(&conditions);
        let has_machine_limit = remaining.is_machine_limit;
        let StartConditions { board, blockers, role_faults, .. } = &conditions;
        let mut plan = StartPlan::default();
        for entry in conditions.ordered_queue() {
            let Some(task) = board.get(&entry.task) else {
                continue;
            };
            if let Some(fault) = role_faults.get(&task.role) {
                plan.role_faults.push((entry.task, fault.clone()));
            } else if let Some(blocker) = blockers.get(&task.id) {
                plan.branch_blockers.push((entry.task, blocker.clone()));
            } else if remaining.slots == 0 || remaining.is_branch_busy(task, board) {
                plan.deferred.push(entry);
            } else if let Some(missing) = remaining.missing_resource(task) {
                plan.resource_waits.push(ResourceWait {
                    held_by: board.holders(missing, conditions.external_usage),
                    is_undeclared: !conditions.declared.contains_key(missing),
                    resource: missing.clone(),
                    task: entry.task,
                });
            } else if let Some(occupied) = remaining.occupied_for(task, board) {
                plan.worktree_waits.push(WorktreeWait { task: entry.task, occupied });
            } else {
                remaining.reserve_for(task, board);
                plan.starting.push(entry.task);
            }
        }
        plan.is_machine_full =
            !plan.deferred.is_empty() && has_machine_limit && remaining.slots == 0;
        plan
    }
}

impl StartConditions<'_> {
    /// Return the tasks that wait to be started, those that go on in front. A goal is
    /// not among them: it begins with the first task beneath it.
    fn ordered_queue(&self) -> Vec<QueueEntry> {
        let is_waiting = |task: &&Task| {
            task.stage == Stage::New
                && self.board.is_leaf(&task.id)
                && !self.in_room.contains(&task.id)
                && self.board.readiness(task) == Readiness::Ready
        };
        let waiting: Vec<&Task> = self.board.tasks().filter(is_waiting).collect();
        let mut queue = self.board.queue_of(&waiting);
        queue.sort_by_key(|entry| !self.resuming.contains(&entry.task));
        queue
    }
}

/// What is left for the tasks that come next.
struct Remaining {
    slots: u64,
    resources: BTreeMap<ResourceId, u64>,
    /// Whether the machine leaves fewer slots than the motor has.
    is_machine_limit: bool,
    worktree_pool: Option<WorktreePool>,
    /// Branches with an agent at work: two would write in one folder.
    busy_branches: BTreeSet<BranchName>,
}

impl Remaining {
    fn new(conditions: &StartConditions) -> Remaining {
        let StartConditions { board, external_usage, worktree_pool, .. } = conditions;
        // In a folder that all share, one agent works at a time.
        let slots = if worktree_pool.is_none() { 1 } else { conditions.slots };
        let of_machine = external_usage
            .slot_limit
            .map(|limit| limit.saturating_sub(external_usage.slots));
        let total = of_machine.unwrap_or(slots);
        let mut working = board.started();
        working.retain(|task| !conditions.released.contains(&task.id));
        let used = working.len().try_into().unwrap_or(u64::MAX);
        let busy = worktree_pool.iter().flat_map(|pool| {
            working.iter().map(|task| board.folder_branch(task, &pool.base).clone())
        });
        let free = conditions.declared.iter().map(|(name, resource)| {
            (name.clone(), board.free_capacity(resource, external_usage))
        });
        Remaining {
            slots: slots.min(total).saturating_sub(used),
            resources: free.collect(),
            is_machine_limit: total < slots,
            busy_branches: busy.collect(),
            worktree_pool: worktree_pool.clone(),
        }
    }

    fn is_branch_busy(&self, task: &Task, board: &Board) -> bool {
        self.worktree_pool.as_ref().is_some_and(|pool| {
            self.busy_branches.contains(board.folder_branch(task, &pool.base))
        })
    }

    /// Return the first resource of the task that is used up.
    fn missing_resource<'a>(&self, task: &'a Task) -> Option<&'a ResourceId> {
        let mut resources = task.resources.iter();
        resources.find(|name| self.resources.get(name).is_none_or(|free| *free == 0))
    }

    /// Return what keeps the folders, if there is none for the task.
    fn occupied_for(
        &self,
        task: &Task,
        board: &Board,
    ) -> Option<Vec<OccupiedWorktree>> {
        match self.worktree_pool.as_ref()?.place_for(task, board)? {
            WorktreePlace::NoneFree(occupied) => Some(occupied),
            _ => None,
        }
    }

    fn reserve_for(&mut self, task: &Task, board: &Board) {
        self.slots -= 1;
        for name in &task.resources {
            if let Some(free) = self.resources.get_mut(name) {
                *free = free.saturating_sub(1);
            }
        }
        if let Some(pool) = &mut self.worktree_pool {
            self.busy_branches.insert(board.folder_branch(task, &pool.base).clone());
            pool.assign(task, board);
        }
    }
}
