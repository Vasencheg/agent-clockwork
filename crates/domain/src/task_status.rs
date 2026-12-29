//! The one status that a board shows for a task: the most pressing one. The person and
//! an agent are shown the same one.

use std::collections::BTreeSet;

use crate::agent_status::AgentStatus;
use crate::board::Board;
use crate::names::TaskId;
use crate::readiness::Readiness;
use crate::stage::Stage;
use crate::task::Task;

/// How a task stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskStatus {
    /// Finished, and nothing is wrong with it.
    Ended,
    /// Handed over with a failed check.
    CheckFailed,
    /// Built on something that has changed since.
    OutOfDate,
    /// A goal under way: how many tasks beneath it are finished.
    Progress { finished: usize, total: usize },
    /// Nothing holds the task up, and this is how its agent does.
    Agent(AgentStatus),
    /// What it waits for.
    Open(Readiness),
}

impl Board {
    /// Return the status of the task. What it waits for goes before its agent.
    pub fn status(&self, task: &Task, agent: Option<&AgentStatus>) -> TaskStatus {
        if task.stage.is_terminal() {
            return if task.stage != Stage::Fixed {
                TaskStatus::Ended
            } else if self.is_out_of_date(task) {
                TaskStatus::OutOfDate
            } else if task.has_failed_check() {
                TaskStatus::CheckFailed
            } else {
                TaskStatus::Ended
            };
        }
        let readiness = self.readiness(task);
        if readiness != Readiness::Ready {
            return TaskStatus::Open(readiness);
        }
        let mut wanted = self.children(&task.id);
        wanted.retain(|child| child.stage != Stage::Abandoned);
        match agent {
            // A goal at rest waits for the tasks beneath it, and is not idle.
            Some(AgentStatus::Idle { .. }) if !wanted.is_empty() => {}
            Some(
                AgentStatus::Unreported { .. }
                | AgentStatus::Untracked { .. }
                | AgentStatus::Unreachable { .. },
            )
            | None => {}
            Some(known) => return TaskStatus::Agent(known.clone()),
        }
        if wanted.is_empty() {
            return TaskStatus::Open(readiness);
        }
        TaskStatus::Progress {
            finished: wanted.iter().filter(|child| child.stage.is_terminal()).count(),
            total: wanted.len(),
        }
    }

    /// Return the IDs of the trees in which some task has work left on it.
    pub fn unfinished_trees(&self) -> BTreeSet<TaskId> {
        let unfinished: Vec<&Task> = self
            .tasks()
            .filter(|task| self.status(task, None) != TaskStatus::Ended)
            .collect();
        self.whole_trees(&unfinished)
    }
}
