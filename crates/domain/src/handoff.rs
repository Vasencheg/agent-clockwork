//! Finished work: whether it is still up to date, and what has to be accepted before
//! it. A goal hands over what the tasks beneath it delivered.

use std::collections::BTreeSet;

use crate::board::Board;
use crate::contract::{BuiltOn, ContractRef, ProvenanceKind};
use crate::failure::Failure;
use crate::names::{ContractName, TaskId};
use crate::stage::Stage;
use crate::task::Task;

/// Finished work that is accepted only after other work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnacceptedProducers {
    pub task: TaskId,
    pub producers: Vec<TaskId>,
    /// What to accept first. A part goes with its finished goal.
    pub goals: Vec<TaskId>,
}

/// Whether finished work can be accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Acceptance {
    Allowed,
    /// These checks failed. It can be accepted with a reason.
    FailedChecks(Vec<TaskId>),
    /// These tasks have to be accepted first.
    UnacceptedProducers(Vec<Task>),
    Refused(Failure),
}

/// What is said when a task is handed over.
#[derive(Debug, Clone, Default)]
pub struct Handover {
    pub report: String,
    /// The reason to go on although a check failed.
    pub despite: String,
    pub deliveries: Vec<(ContractName, String)>,
    /// How the values were made, and with what or by whom.
    pub made: Option<ProvenanceKind>,
    pub source: String,
}

/// What a goal promised and nothing beneath it delivers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnproducedContracts {
    pub names: Vec<ContractName>,
    /// The abandoned tasks beneath it that had promised one of them.
    pub abandoned: Vec<TaskId>,
}

impl Board {
    /// Return whether something the task was built on was changed or sent back since.
    pub fn is_out_of_date(&self, task: &Task) -> bool {
        task.built_on.iter().any(|used| {
            let Some(producer) = self.get(&used.source.task) else {
                return true;
            };
            let Some(promise) = producer.promise(&used.source.name) else {
                return true;
            };
            promise.delivery.as_ref() != Some(&used.delivery)
                || !used.is_of_round(producer.sent_back)
        })
    }

    /// Return whether something it was built on, at any distance, is being redone.
    pub fn is_being_redone(&self, task: &Task) -> bool {
        let mut seen = BTreeSet::new();
        let mut to_check = vec![task];
        while let Some(next) = to_check.pop() {
            for used in &next.built_on {
                let Some(producer) = self.get(&used.source.task) else {
                    continue;
                };
                if producer.stage == Stage::Abandoned || !seen.insert(&producer.id) {
                    continue;
                }
                if !producer.stage.is_terminal() || self.is_out_of_date(producer) {
                    return true;
                }
                to_check.push(producer);
            }
        }
        false
    }

    /// Return the finished work beneath a task that is out of date.
    pub fn outdated_beneath(&self, id: &TaskId) -> Vec<&TaskId> {
        let mut beneath = self.descendants(id);
        beneath.retain(|task| task.stage == Stage::Fixed && self.is_out_of_date(task));
        beneath.into_iter().map(|task| &task.id).collect()
    }

    /// Return the failed checks of a task and of all beneath it. What was accepted
    /// already does not count.
    pub fn failed_beneath(&self, id: &TaskId) -> Vec<TaskId> {
        let mut failed = self.descendants(id);
        failed.extend(self.get(id));
        failed.retain(|task| task.has_open_failure());
        failed.into_iter().map(|task| task.id.clone()).collect()
    }

    /// Return what a goal promised and no task beneath it does, or `None` if nothing.
    pub fn unproduced_contracts(&self, id: &TaskId) -> Option<UnproducedContracts> {
        if self.is_leaf(id) {
            return None;
        }
        let beneath = self.descendants(id);
        let (abandoned, active): (Vec<&Task>, Vec<&Task>) =
            beneath.into_iter().partition(|task| task.stage == Stage::Abandoned);
        let mut names: Vec<ContractName> = Vec::new();
        for contract in &self.get(id)?.provides {
            if active.iter().all(|task| task.promise(&contract.name).is_none()) {
                names.push(contract.name.clone());
            }
        }
        if names.is_empty() {
            return None;
        }
        let promised_one =
            |task: &&Task| names.iter().any(|name| task.promise(name).is_some());
        let abandoned = abandoned.into_iter().filter(promised_one);
        let abandoned = abandoned.map(|task| task.id.clone()).collect();
        Some(UnproducedContracts { names, abandoned })
    }

    /// Return what the task needs as it was delivered now.
    pub fn inputs_of(&self, task: &Task) -> Vec<BuiltOn> {
        let input = |source: &ContractRef| {
            let producer = self.get(&source.task)?;
            Some(BuiltOn {
                source: source.clone(),
                delivery: producer.promise(&source.name)?.delivery.clone()?,
                round: Some(producer.sent_back),
            })
        };
        task.requires.iter().filter_map(input).collect()
    }

    /// Return the checks that failed: those of the task and of all beneath it, and then
    /// those of other work that checked what the task delivers now. What was accepted
    /// already does not count.
    pub fn failed_checks(&self, task: &Task) -> Vec<TaskId> {
        let mut names = self.failed_beneath(&task.id);
        let has_checked = |other: &&Task| {
            other.built_on.iter().any(|used| used.source.task == task.id)
                && !self.is_out_of_date(other)
        };
        for other in self.tasks().filter(has_checked) {
            if other.has_open_failure() && !names.contains(&other.id) {
                names.push(other.id.clone());
            }
        }
        names
    }

    /// Return what has to be accepted before `task`, or `None` when nothing has. Work
    /// that is unfinished or out of date is sent back first, and waits for nothing.
    pub fn unaccepted_producers(&self, task: &Task) -> Option<UnacceptedProducers> {
        if self.has_unfinished_children(&task.id)
            || self.is_out_of_date(task)
            || !self.outdated_beneath(&task.id).is_empty()
        {
            return None;
        }
        let tree = self.tree(&task.id);
        let mut producers = BTreeSet::new();
        for member in tree.iter().filter_map(|id| self.get(id)) {
            if member.stage == Stage::Fixed {
                let sources = member.built_on.iter().map(|used| &used.source.task);
                producers.extend(sources.filter(|source| !tree.contains(*source)));
            }
        }
        let mut unaccepted = Vec::new();
        let mut goals = Vec::new();
        for producer in producers.into_iter().filter_map(|id| self.get(id)) {
            if producer.stage.is_accepted_or_dropped() {
                continue;
            }
            unaccepted.push(producer.id.clone());
            let goal = self.accepted_with(producer, task);
            if !goals.contains(goal) {
                goals.push(goal.clone());
            }
        }
        if goals.is_empty() {
            return None;
        }
        Some(UnacceptedProducers {
            task: task.id.clone(),
            producers: unaccepted,
            goals,
        })
    }

    /// Return the topmost finished goal over `producer` that is not over `task`.
    fn accepted_with<'a>(&'a self, producer: &'a Task, task: &Task) -> &'a TaskId {
        let over_task = self.ancestors(&task.id);
        let mut finished = self.ancestors(&producer.id);
        finished.retain(|goal| goal.stage == Stage::Fixed && !over_task.contains(goal));
        &finished.pop().unwrap_or(producer).id
    }

    /// Return what the task waits for, or `None` when the person has to act on it now.
    ///
    /// Waiting helps only while the other work gets its own turn. It gets none under an
    /// abandoned goal, or when it waits for `task` in return.
    pub fn acceptance_blocker(&self, task: &Task) -> Option<UnacceptedProducers> {
        let unaccepted = self.unaccepted_producers(task)?;
        if unaccepted.goals.iter().all(|goal| self.is_under_abandoned(goal)) {
            return None;
        }
        let mut reached = BTreeSet::new();
        let mut ahead = unaccepted.goals.clone();
        while let Some(id) = ahead.pop() {
            if id == task.id {
                return None;
            }
            let goal = self.get(&id).filter(|goal| goal.stage == Stage::Fixed);
            if reached.insert(id.clone())
                && let Some(further) =
                    goal.and_then(|goal| self.unaccepted_producers(goal))
            {
                ahead.extend(further.goals);
            }
        }
        Some(unaccepted)
    }

    /// Order finished work so that what other work was built on comes before it.
    pub fn producers_first(&self, finished: Vec<TaskId>) -> Vec<TaskId> {
        let mut waiting: Vec<TaskId> = Vec::new();
        for id in finished {
            if !waiting.contains(&id) {
                waiting.push(id);
            }
        }
        let mut ordered = Vec::new();
        while !waiting.is_empty() {
            let id = waiting.remove(0);
            self.place_after_producers(id, &mut waiting, &mut ordered);
        }
        ordered
    }

    /// Move the producers of a task from `waiting` to `ordered`, and then add the task.
    /// Each is taken out first, so work that was built on each other ends too.
    fn place_after_producers(
        &self,
        id: TaskId,
        waiting: &mut Vec<TaskId>,
        ordered: &mut Vec<TaskId>,
    ) {
        let tree = self.tree(&id);
        let members = tree.iter().filter_map(|id| self.get(id));
        let sources: BTreeSet<&TaskId> = members
            .flat_map(|member| &member.built_on)
            .map(|used| &used.source.task)
            .collect();
        for other in waiting.clone() {
            let is_producer = self.tree(&other).iter().any(|id| sources.contains(id));
            if is_producer && waiting.contains(&other) {
                waiting.retain(|id| *id != other);
                self.place_after_producers(other, waiting, ordered);
            }
        }
        ordered.push(id);
    }

    /// Return the finished work that the person is not called to yet.
    pub fn accepted_later(&self) -> Vec<UnacceptedProducers> {
        self.tasks()
            .filter(|task| task.stage == Stage::Fixed && self.parent_of(task).is_none())
            .filter(|task| !task.has_failed_check())
            .filter_map(|task| self.acceptance_blocker(task))
            .collect()
    }
}
