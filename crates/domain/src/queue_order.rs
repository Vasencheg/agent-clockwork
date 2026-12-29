//! Which of the tasks that are ready comes first.
//!
//! They are compared level by level from the goal down, so an urgent part gets ahead
//! only within its own goal. A task that others wait for has the place of the first of
//! them: urgent work is not held up by a slow producer.

use std::collections::BTreeSet;

use crate::board::Board;
use crate::names::TaskId;
use crate::stage::{Priority, Stage};
use crate::task::Task;

/// A task in the queue, and the one whose place it has. That is its own as a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueEntry {
    pub task: TaskId,
    pub priority_source: TaskId,
}

/// One level on the way down to a task: the lowest comes first.
type Step = (Priority, bool, i64, TaskId);

impl Board {
    /// Return the tasks in the order in which they start.
    pub fn queue_of(&self, tasks: &[&Task]) -> Vec<QueueEntry> {
        let mut queue = Vec::new();
        for task in tasks {
            let mut candidates = self.tasks_waiting_on(task);
            candidates.push(task);
            let path_and_task =
                |task: &Task| (self.path_from_goal(task), task.id.clone());
            let first = candidates.into_iter().map(path_and_task).min();
            if let Some((path, source)) = first {
                let entry =
                    QueueEntry { task: task.id.clone(), priority_source: source };
                queue.push((path, self.path_from_goal(task), entry));
            }
        }
        queue
            .sort_by(|first, second| (&first.0, &first.1).cmp(&(&second.0, &second.1)));
        queue.into_iter().map(|(_, _, entry)| entry).collect()
    }

    fn path_from_goal(&self, task: &Task) -> Vec<Step> {
        let mut path = self.ancestors(&task.id);
        path.insert(0, task);
        path.reverse();
        let step = |task: &Task| {
            let is_new = task.stage == Stage::New;
            (task.priority, is_new, task.added.unwrap_or(0), task.id.clone())
        };
        path.into_iter().map(step).collect()
    }

    /// Return the unfinished tasks that wait for this one, also by way of others and of
    /// the goals above.
    fn tasks_waiting_on(&self, task: &Task) -> Vec<&Task> {
        let mut consumers = BTreeSet::new();
        let mut waiting = Vec::new();
        let mut to_check = vec![task.id.clone()];
        while let Some(current) = to_check.pop() {
            let mut producers: BTreeSet<&TaskId> =
                self.ancestors(&current).into_iter().map(|goal| &goal.id).collect();
            producers.insert(&current);
            for consumer in self.tasks().filter(|task| !task.stage.is_terminal()) {
                let needs = |id: &TaskId| {
                    consumer.requires.iter().any(|needed| needed.task == *id)
                };
                if consumer.id != task.id
                    && producers.iter().any(|producer| needs(producer))
                    && consumers.insert(&consumer.id)
                {
                    waiting.push(consumer);
                    to_check.push(consumer.id.clone());
                }
            }
        }
        waiting
    }
}
