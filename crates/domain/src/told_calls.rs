//! Which calls were told, and which are to be told now.
//!
//! The same is not told twice. When what a call is about is over, the record of it
//! goes, so that it is told again if it comes back.

use std::collections::BTreeSet;

use crate::agent_status::{AgentStatus, AgentStatuses};
use crate::board::Board;
use crate::call::{Call, CallReason, Recipient};
use crate::room::RoomStatus;
use crate::task::Task;

/// The records of the calls that were told, as `Call::record` writes them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToldCalls(pub BTreeSet<String>);

impl ToldCalls {
    /// Return whether the recipient of the call was told.
    pub fn has(&self, call: &Call) -> bool {
        self.0.contains(&call.record())
    }

    /// Return whether the person was told, also where the call is for a planner.
    fn has_reached_person(&self, call: &Call) -> bool {
        self.0.contains(&call.record_for_person())
    }

    /// Return whether the recipient and the person know all of the calls.
    pub fn knows_all(&self, calls: &[Call]) -> bool {
        calls.iter().all(|call| self.has(call) && self.has_reached_person(call))
    }

    /// Give the person the calls that they were told because a planner did not act on
    /// them.
    pub fn with_escalations(&self, mut calls: Vec<Call>) -> Vec<Call> {
        for call in &mut calls {
            if self.has_reached_person(call) {
                call.recipient = Recipient::Person;
            }
        }
        calls
    }

    /// Return the records of what is over: none of the `pending` calls is about it. The
    /// records of a task whose agent cannot be asked for stay.
    pub fn ended_records(&self, pending: &[Call]) -> BTreeSet<String> {
        let subjects: BTreeSet<String> =
            pending.iter().map(|call| subject_of(&call.record()).to_string()).collect();
        let mut unreachable = BTreeSet::new();
        for call in pending {
            if call.reason == CallReason::AgentUnreachable {
                unreachable.extend(call.task.as_ref().map(ToString::to_string));
            }
        }
        let is_over = |record: &&String| {
            let subject = subject_of(record);
            let task = subject.split('|').next().unwrap_or_default();
            !subjects.contains(subject) && !unreachable.contains(task)
        };
        self.0.iter().filter(is_over).cloned().collect()
    }

    /// Return the records of the pending calls that a planner was told, and who then
    /// ended its turn without acting on them or asking.
    pub fn unattended(
        &self,
        pending: &[Call],
        board: &Board,
        agents: &AgentStatuses,
        room: Option<&RoomStatus>,
    ) -> BTreeSet<String> {
        let has_ended_turn = |call: &&Call| match &call.recipient {
            Recipient::Person => false,
            Recipient::Planner { task, .. } => {
                !board.get(task).is_some_and(is_asking)
                    && agents.get(task).is_some_and(AgentStatus::is_idle)
            }
            Recipient::Room { role } => {
                // The room serves the whole project, so its question can be on the task
                // or on a goal above.
                let task = call.task.as_ref().and_then(|id| board.get(id));
                let mut tasks: Vec<&Task> =
                    task.map(|task| board.ancestors(&task.id)).unwrap_or_default();
                tasks.extend(task);
                let rests = room
                    .is_some_and(|room| room.agent.is_idle() || room.agent.is_gone());
                rests && !tasks.iter().any(|task| task.role == *role && is_asking(task))
            }
        };
        let recorded = pending.iter().filter(|call| self.has(call));
        recorded.filter(has_ended_turn).map(Call::record).collect()
    }
}

/// Return what a record is about, without who was told.
fn subject_of(record: &str) -> &str {
    record.split_once('|').map_or(record, |(_, subject)| subject)
}

fn is_asking(task: &Task) -> bool {
    task.pending_question().is_some()
}

/// The calls of the round before.
///
/// Something has to hold for two rounds before it is told: an agent can be between
/// two turns for a moment.
#[derive(Debug, Clone, Default)]
pub struct PreviousCalls {
    pub pending: BTreeSet<String>,
    pub unattended: BTreeSet<String>,
}

impl PreviousCalls {
    /// Return the calls to tell now. Those that a planner left lying go to the person.
    pub fn due(&self, pending: &[Call], unattended: &BTreeSet<String>) -> Vec<Call> {
        let mut due = pending.to_vec();
        due.retain(|call| self.pending.contains(&call.record()));
        for call in pending {
            let record = call.record();
            if unattended.contains(&record) && self.unattended.contains(&record) {
                due.push(Call { recipient: Recipient::Person, ..call.clone() });
            }
        }
        due
    }
}
