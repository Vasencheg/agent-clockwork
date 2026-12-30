//! Tell each one who has to act, once.
//!
//! Who that is, is computed in `domain/src/call.rs`. The person is told by the notice
//! command, a planner in its terminal or in the room. What was told is written down, so
//! that the next rounds of the motor do not repeat it.

use std::collections::BTreeSet;
use std::path::Path;

use cwk_adapters::host::Host;
use cwk_adapters::{delivery_log, motor, notice, prompts, room_file, settings};
use cwk_domain::board::Board;
use cwk_domain::call::{Call, Recipient};
use cwk_domain::event::Event;
use cwk_domain::failure::{Failure, Result};
use cwk_domain::motor::MotorFault;
use cwk_domain::names::{ProposalId, RoleName, TaskId};
use cwk_domain::prompt::render;
use cwk_domain::proposal::{Proposal, ProposalMap, Resolution};
use cwk_domain::told_calls::PreviousCalls;

use crate::bookkeeping;
use crate::live_state::LiveState;
use crate::room_keeper::RoomKeeper;
use crate::session_hook::InstructionWriter;

/// Words what the motor tells. It is made in the layer that knows how texts look.
pub trait MessageWriter: InstructionWriter {
    /// Return a call as a notice for the person. `role` is that of the task.
    fn notice(&self, call: &Call, role: Option<&RoleName>) -> String;
    /// Return a call as an agent is told it.
    fn message(&self, call: &Call) -> String;
    /// Return what a planner is told about proposals to decide on.
    fn undecided(&self, proposals: &[Proposal]) -> String;
    /// Return the notice about a fault of the motor. `log` is where it writes, if that
    /// is not a terminal.
    fn motor_fault(
        &self,
        fault: MotorFault,
        failure: &Failure,
        log: Option<&Path>,
    ) -> String;
}

/// Tells the calls of one board as it is now.
pub struct Notifier<'a> {
    pub root: &'a Path,
    pub host: &'static dyn Host,
    pub writer: &'a dyn MessageWriter,
    pub board: &'a Board,
    pub proposals: &'a ProposalMap,
    pub live: &'a LiveState,
}

/// The calls that were told, and what went wrong.
#[derive(Default)]
pub struct Deliveries {
    pub announced: Vec<Call>,
    /// Messages that did not arrive. They are sent again.
    pub failures: Vec<Failure>,
    /// Why some recipients could not be told at all.
    pub failed_steps: Vec<Failure>,
}

impl Notifier<'_> {
    /// Return the calls to tell now, and keep the present ones for the next round.
    pub fn due(&self, previous: &mut PreviousCalls) -> Vec<Call> {
        let LiveState { agents, room, calls, .. } = self.live;
        let records = delivery_log::told_calls(self.root);
        let unattended = records.unattended(calls, self.board, agents, room.as_ref());
        let due = previous.due(calls, &unattended);
        let pending = calls.iter().map(Call::record).collect();
        *previous = PreviousCalls { pending, unattended };
        due
    }

    /// Tell each of these calls that was not told yet, all for one recipient together.
    /// Records of what is over are dropped.
    pub fn deliver(&self, mut due: Vec<Call>) -> Result<Deliveries> {
        let over = delivery_log::told_calls(self.root).ended_records(&self.live.calls);
        delivery_log::update_told_calls(self.root, &[], |record| {
            over.contains(record)
        })?;
        let mut deliveries = Deliveries::default();
        while let Some(first) = due.first() {
            let recipient = first.recipient.clone();
            let (batch, others): (Vec<Call>, Vec<Call>) =
                due.into_iter().partition(|call| call.recipient == recipient);
            due = others;
            // The others are told all the same.
            if let Err(failure) = self.tell(&recipient, batch, &mut deliveries) {
                deliveries.failed_steps.push(failure);
            }
        }
        Ok(deliveries)
    }

    /// Tell one recipient those of its calls that it does not know. A command can have
    /// told them since the round began, so the records are read again.
    fn tell(
        &self,
        recipient: &Recipient,
        mut batch: Vec<Call>,
        deliveries: &mut Deliveries,
    ) -> Result<()> {
        // Only a round tells the person, and a notice may take long.
        let _lock = match recipient {
            Recipient::Person => None,
            Recipient::Planner { .. } | Recipient::Room { .. } => {
                Some(delivery_log::lock_deliveries(self.root)?)
            }
        };
        let records = delivery_log::told_calls(self.root);
        batch.retain(|call| !records.has(call));
        if batch.is_empty() {
            return Ok(());
        }
        let failures = &mut deliveries.failures;
        let is_told = match recipient {
            Recipient::Person => self.tell_person(&batch, failures)?,
            Recipient::Planner { task, .. } => {
                self.tell_planner(task, &batch, failures)?
            }
            Recipient::Room { .. } => self.tell_room(&batch, failures)?,
        };
        if is_told {
            let events: Vec<Event> = batch.iter().map(told_event).collect();
            let written = bookkeeping::write_down(self.root, &events, None);
            deliveries.failed_steps.extend(written.err());
            deliveries.announced.extend(batch);
        }
        Ok(())
    }

    fn tell_person(&self, batch: &[Call], failures: &mut Vec<Failure>) -> Result<bool> {
        let command = settings::notice_command(self.root).unwrap_or_else(|failure| {
            failures.push(failure);
            settings::default_notice_command()
        });
        if command.is_empty() {
            return Ok(false);
        }
        let lines = batch.iter().map(|call| {
            let task = call.task.as_ref().and_then(|id| self.board.get(id));
            self.writer.notice(call, task.map(|task| &task.role))
        });
        let mut text = lines.collect::<Vec<_>>().join("\n");
        let count = self.count_proposals(batch);
        if count > 0 {
            text.push_str(&format!("\nProposals to decide on: {count}"));
        }
        // Before it is sent: if it could not be written down, it would come each round.
        self.write_down(batch)?;
        self.check_sent(notice::send(&command, &text), batch, failures)
    }

    fn tell_planner(
        &self,
        task: &TaskId,
        batch: &[Call],
        failures: &mut Vec<Failure>,
    ) -> Result<bool> {
        let agent = task.to_string();
        if !self.host.status_of(&agent, self.root).is_idle() {
            return Ok(false);
        }
        let beneath = self.board.proposals_under(task, self.proposals);
        let text = self.prompt(batch, beneath)?;
        self.write_down(batch)?;
        Ok(keep_told(self.host.send_text(&agent, &text), failures))
    }

    fn tell_room(&self, batch: &[Call], failures: &mut Vec<Failure>) -> Result<bool> {
        let Some(room) = room_file::read(self.root)? else {
            return Ok(false);
        };
        let status = self.host.status_of(&room.id.to_string(), self.root);
        if !(status.is_idle() || status.is_gone()) {
            return Ok(false);
        }
        let text = self.prompt(batch, self.live.proposals_for_room.clone())?;
        self.write_down(batch)?;
        let keeper = RoomKeeper { root: self.root, writer: self.writer };
        let sent =
            keeper.send_text(self.host, &room, &status, &text, &subjects_of(batch));
        Ok(keep_told(sent, failures))
    }

    fn write_down(&self, batch: &[Call]) -> Result<()> {
        let records: Vec<String> = batch.iter().map(Call::record).collect();
        delivery_log::update_told_calls(self.root, &records, |_| false)
    }

    /// Return whether the person was told. If not, they are told in a later round.
    fn check_sent(
        &self,
        sent: Result<()>,
        batch: &[Call],
        failures: &mut Vec<Failure>,
    ) -> Result<bool> {
        let Err(failure) = sent else {
            return Ok(true);
        };
        failures.push(failure);
        let records: BTreeSet<String> = batch.iter().map(Call::record).collect();
        delivery_log::update_told_calls(self.root, &[], |record| {
            records.contains(record)
        })?;
        Ok(false)
    }

    /// Return the calls as a planner is told them, then the proposals without a call.
    fn prompt(&self, batch: &[Call], proposals: Vec<Proposal>) -> Result<String> {
        let messages: Vec<String> =
            batch.iter().map(|call| self.writer.message(call)).collect();
        let mut text = messages.join("\n");
        let others = without_call(proposals, batch);
        if !others.is_empty() {
            text.push_str(&format!("\n\n{}", self.writer.undecided(&others)));
        }
        let templates = prompts::read(self.root)?;
        render(prompts::CALLS_FOR_PLANNER, &templates, &[("CALLS", &text)])
    }

    /// Return how many proposals beneath the tasks of these calls are for the person to
    /// decide and have no call of their own.
    fn count_proposals(&self, batch: &[Call]) -> usize {
        let mut beneath: BTreeSet<ProposalId> = BTreeSet::new();
        for task in batch.iter().filter_map(|call| call.task.as_ref()) {
            let proposals = self.board.proposals_under(task, self.proposals);
            beneath.extend(
                without_call(proposals, batch).into_iter().map(|proposal| proposal.id),
            );
        }
        let for_room = self.live.proposals_for_room.iter();
        for_room.filter(|proposal| beneath.contains(&proposal.id)).count()
    }
}

/// Return whether an agent was told its calls. The records stay after a failure: the
/// calls go to the person then, as those that a planner left lying.
fn keep_told(sent: Result<()>, failures: &mut Vec<Failure>) -> bool {
    let is_sent = sent.is_ok();
    failures.extend(sent.err());
    is_sent
}

/// Tell the person what is wrong with the motor.
pub fn report_fault(
    root: &Path,
    writer: &dyn MessageWriter,
    fault: MotorFault,
    failure: &Failure,
) -> Result<()> {
    let command = settings::notice_command(root);
    let command = command.unwrap_or_else(|_| settings::default_notice_command());
    let log = motor::log_of_this_motor(root);
    notice::send(&command, &writer.motor_fault(fault, failure, log.as_deref()))
}

/// Return the open proposals that none of the calls is about.
fn without_call(mut proposals: Vec<Proposal>, batch: &[Call]) -> Vec<Proposal> {
    proposals.retain(|proposal| {
        proposal.resolution == Resolution::Open
            && !batch.iter().any(|call| call.proposal.as_ref() == Some(&proposal.id))
    });
    proposals
}

/// Return the names of what the calls are about.
fn subjects_of(batch: &[Call]) -> String {
    let subject = |call: &Call| {
        let proposal = call.proposal.as_ref().map(ToString::to_string);
        call.task.as_ref().map(ToString::to_string).or(proposal).unwrap_or_default()
    };
    batch.iter().map(subject).collect::<Vec<_>>().join(", ")
}

fn told_event(call: &Call) -> Event {
    Event::CallTold {
        task: call.task.clone(),
        recipient: match &call.recipient {
            Recipient::Person => "the person".to_string(),
            Recipient::Planner { role, .. } | Recipient::Room { role } => {
                role.to_string()
            }
        },
        reason: call.reason,
        proposal: call.proposal.clone(),
    }
}
