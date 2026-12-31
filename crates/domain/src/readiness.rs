//! What stands between a task and the work on it. The stage is kept on the task, and
//! this is worked out from the whole board each time.

use std::collections::BTreeSet;

use crate::board::Board;
use crate::contract::ContractRef;
use crate::names::TaskId;
use crate::question::Audience;
use crate::stage::Stage;
use crate::task::{HaltKind, Task};

/// What a task waits for. The first that is true counts, in this order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Readiness {
    /// It is stopped and waits for a decision.
    Stopped(HaltKind),
    /// Its question has no answer yet.
    Asked(Audience),
    /// It needs contracts that no task on the board promises.
    Unpromised(Vec<ContractRef>),
    /// It needs contracts of tasks that ended without delivering them.
    Stranded(Vec<ContractRef>),
    /// Other tasks have yet to deliver what it needs, or a check it needs has failed.
    Waiting(Vec<ContractRef>),
    /// Nothing.
    Ready,
}

impl Board {
    /// Return whether the task is new work that waits for nothing on the board. A goal is
    /// not: it begins with the first task beneath it.
    pub fn is_ready_to_start(&self, task: &Task) -> bool {
        task.stage == Stage::New
            && self.is_leaf(&task.id)
            && self.readiness(task) == Readiness::Ready
    }

    /// Return whether unfinished work waits for a check of this task that failed.
    pub fn is_failure_awaited(&self, task: &Task) -> bool {
        let is_unusable = |name| {
            task.promise(name)
                .is_some_and(|promise| promise.failed() && !task.is_usable(promise))
        };
        self.tasks().filter(|other| !other.stage.is_terminal()).any(|other| {
            let mut needs = other.requires.iter();
            needs.any(|needed| needed.task == task.id && is_unusable(&needed.name))
        })
    }

    /// Return whether `producer` is finished only after one of the `later` tasks is,
    /// because it needs something of theirs or they are beneath it.
    pub fn comes_after(&self, producer: &TaskId, later: &BTreeSet<TaskId>) -> bool {
        let mut seen = BTreeSet::new();
        let mut to_check = vec![producer.clone()];
        while let Some(id) = to_check.pop() {
            if later.contains(&id) {
                return true;
            }
            let Some(task) = self.get(&id).filter(|_| seen.insert(id.clone())) else {
                continue;
            };
            if task.stage != Stage::Abandoned {
                to_check.extend(task.requires.iter().map(|needed| needed.task.clone()));
                to_check
                    .extend(self.children(&id).iter().map(|child| child.id.clone()));
            }
        }
        false
    }

    /// Return what the task waits for.
    pub fn readiness(&self, task: &Task) -> Readiness {
        if let Some(halt) = &task.stopped_by {
            return Readiness::Stopped(halt.kind);
        }
        if let Some(question) = task.pending_question() {
            return Readiness::Asked(question.audience.clone());
        }
        let mut unpromised = Vec::new();
        let mut unreachable = Vec::new();
        let mut unmet = Vec::new();
        for needed in &task.requires {
            let producer = self.get(&needed.task);
            let promise = producer.and_then(|producer| producer.promise(&needed.name));
            match (producer, promise) {
                (Some(producer), Some(contract)) if producer.is_usable(contract) => {}
                (Some(producer), Some(_))
                    if producer.stage.is_accepted_or_dropped()
                        || self.is_under_abandoned(&producer.id) =>
                {
                    unreachable.push(needed.clone());
                }
                (Some(_), Some(_)) => unmet.push(needed.clone()),
                _ => unpromised.push(needed.clone()),
            }
        }
        if !unpromised.is_empty() {
            Readiness::Unpromised(unpromised)
        } else if !unreachable.is_empty() {
            Readiness::Stranded(unreachable)
        } else if !unmet.is_empty() {
            Readiness::Waiting(unmet)
        } else {
            Readiness::Ready
        }
    }
}
