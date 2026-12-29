//! Who is told now, and what is told again.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use std::collections::BTreeSet;

use cwk_domain::agent_status::{AgentStatus, AgentStatuses};
use cwk_domain::board::Board;
use cwk_domain::call::{Call, CallReason, Recipient};
use cwk_domain::names::{RoleName, TaskId};
use cwk_domain::question::{Audience, Question};
use cwk_domain::stage::Stage;
use cwk_domain::task::Task;
use cwk_domain::told_calls::{PreviousCalls, ToldCalls};

fn id(text: &str) -> TaskId {
    TaskId::new(text).unwrap()
}

fn architect() -> RoleName {
    RoleName::new("architect").unwrap()
}

/// A question of peb-2 to the planner of peb-1.
fn call(text: &str) -> Call {
    Call {
        recipient: Recipient::Planner { task: id("peb-1"), role: architect() },
        reason: CallReason::Asked,
        task: Some(id("peb-2")),
        detail: text.to_string(),
        round: 0,
        proposal: None,
        remedy: None,
    }
}

fn for_person(call: &Call) -> Call {
    Call { recipient: Recipient::Person, ..call.clone() }
}

fn told(calls: &[Call]) -> ToldCalls {
    ToldCalls(calls.iter().map(Call::record).collect())
}

fn goal() -> Task {
    let goal = Task::new(id("peb-1"), architect(), "Open");
    Task { stage: Stage::InProgress, ..goal }
}

fn unattended(goal: Task, agent: AgentStatus) -> BTreeSet<String> {
    let calls = [call("Left?")];
    let agents = AgentStatuses::from([(id("peb-1"), agent)]);
    told(&calls).unattended(&calls, &Board::new(vec![goal]), &agents, None)
}

#[test]
fn a_planner_who_ended_its_turn_left_the_call_lying() {
    let record = BTreeSet::from([call("Left?").record()]);
    assert_eq!(unattended(goal(), AgentStatus::Idle { turn: 1 }), record);
    assert!(unattended(goal(), AgentStatus::Working { turn: 1 }).is_empty());
}

#[test]
fn a_planner_who_asked_waits_itself() {
    let question = Question {
        text: "Which?".to_string(),
        audience: Audience::Person,
        merge: None,
        answer: None,
    };
    let goal = Task { question: Some(question), ..goal() };
    assert!(unattended(goal, AgentStatus::Idle { turn: 1 }).is_empty());
}

#[test]
fn a_call_is_told_when_it_holds_for_two_rounds() {
    let calls = [call("Left?")];
    let nothing = BTreeSet::new();
    assert!(PreviousCalls::default().due(&calls, &nothing).is_empty());
    let pending = BTreeSet::from([calls[0].record()]);
    let previous = PreviousCalls { pending, unattended: BTreeSet::new() };
    assert_eq!(previous.due(&calls, &nothing), calls);
}

#[test]
fn a_call_left_lying_for_two_rounds_goes_to_the_person() {
    let calls = [call("Left?")];
    let records = BTreeSet::from([calls[0].record()]);
    let previous =
        PreviousCalls { pending: BTreeSet::new(), unattended: records.clone() };
    assert_eq!(previous.due(&calls, &records), [for_person(&calls[0])]);
}

#[test]
fn the_person_keeps_a_call_they_were_told() {
    let calls = vec![call("Left?"), call("Right?")];
    let records = told(&[for_person(&calls[0])]);
    let shown = records.with_escalations(calls.clone());
    assert_eq!(shown, [for_person(&calls[0]), calls[1].clone()]);
}

#[test]
fn what_is_over_can_be_told_again() {
    let (left, right) = (call("Left?"), call("Right?"));
    let records = told(&[left.clone(), for_person(&left), right.clone()]);
    assert!(!records.knows_all(std::slice::from_ref(&right)));
    let over = BTreeSet::from([left.record(), for_person(&left).record()]);
    assert_eq!(records.ended_records(&[right]), over);
}

#[test]
fn nothing_is_over_for_a_task_whose_agent_cannot_be_asked_for() {
    let unreachable = Call { reason: CallReason::AgentUnreachable, ..call("down") };
    let records = told(&[call("Left?")]);
    assert!(records.ended_records(&[unreachable]).is_empty());
}
