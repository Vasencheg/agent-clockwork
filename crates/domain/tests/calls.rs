//! Who is called for what.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use std::collections::BTreeMap;

use cwk_domain::agent_status::{AgentStatus, AgentStatuses};
use cwk_domain::board::Board;
use cwk_domain::branch_blocker::BranchBlocker;
use cwk_domain::call::{Call, CallReason, CallSources, Recipient};
use cwk_domain::names::{RoleName, TaskId};
use cwk_domain::proposal::ProposalMap;
use cwk_domain::question::{Audience, Question};
use cwk_domain::room::RoomStatus;
use cwk_domain::stage::Stage;
use cwk_domain::task::Task;

fn id(text: &str) -> TaskId {
    TaskId::new(text).unwrap()
}

fn architect() -> RoleName {
    RoleName::new("architect").unwrap()
}

fn task(name: &str, parent: Option<&str>, role: &str, stage: Stage) -> Task {
    Task {
        stage,
        parent: parent.map(id),
        ..Task::new(id(name), RoleName::new(role).unwrap(), name)
    }
}

/// A goal of the architect with one task beneath it, which asked the architect.
fn asked() -> Board {
    let mut part = task("peb-0002", Some("peb-0001"), "esp32-app", Stage::InProgress);
    let text = "Left or right?".to_string();
    part.question = Some(Question {
        text,
        audience: Audience::Role(architect()),
        merge: None,
        answer: None,
    });
    Board::new(vec![task("peb-0001", None, "architect", Stage::InProgress), part])
}

fn calls(
    board: &Board,
    agents: &AgentStatuses,
    room: Option<&RoomStatus>,
) -> Vec<Call> {
    CallSources {
        board,
        agents,
        room,
        proposals: &ProposalMap::new(),
        blockers: &BTreeMap::new(),
        failed_starts: &BTreeMap::new(),
    }
    .pending()
}

#[test]
fn a_question_goes_to_the_agent_on_the_goal() {
    let agents =
        AgentStatuses::from([(id("peb-0001"), AgentStatus::Working { turn: 1 })]);
    let calls = calls(&asked(), &agents, None);
    assert_eq!(calls.len(), 1);
    let planner = Recipient::Planner { task: id("peb-0001"), role: architect() };
    assert_eq!((calls[0].reason, &calls[0].recipient), (CallReason::Asked, &planner));
}

#[test]
fn it_goes_to_the_room_when_the_goal_has_no_agent() {
    let room = RoomStatus { role: architect(), agent: AgentStatus::NotStarted };
    let calls = calls(&asked(), &AgentStatuses::new(), Some(&room));
    assert_eq!(calls[0].recipient, Recipient::Room { role: architect() });
}

#[test]
fn it_goes_to_the_person_when_no_planner_can_hear_it() {
    let calls = calls(&asked(), &AgentStatuses::new(), None);
    assert_eq!(calls[0].recipient, Recipient::Person);
}

#[test]
fn finished_work_without_a_goal_waits_for_the_person() {
    let board = Board::new(vec![task("peb-0001", None, "esp32-app", Stage::Fixed)]);
    let calls = calls(&board, &AgentStatuses::new(), None);
    assert_eq!(calls[0].reason, CallReason::ToAccept);
}

#[test]
fn a_told_call_is_recorded_in_the_words_of_the_file() {
    let calls = calls(&asked(), &AgentStatuses::new(), None);
    assert_eq!(calls[0].record_for_person(), "person|peb-0002|ASKED|0|Left or right?");
}

#[test]
fn many_tasks_that_miss_one_branch_make_one_call() {
    let goal = task("peb-0001", None, "architect", Stage::New);
    let part = |name| task(name, Some("peb-0001"), "dev", Stage::New);
    let board = Board::new(vec![goal, part("peb-0002"), part("peb-0003")]);
    let missing = BranchBlocker::Missing { goal: id("peb-0001") };
    let blockers =
        [(id("peb-0002"), missing.clone()), (id("peb-0003"), missing)].into();
    let calls = CallSources {
        board: &board,
        agents: &AgentStatuses::new(),
        room: None,
        proposals: &ProposalMap::new(),
        blockers: &blockers,
        failed_starts: &BTreeMap::new(),
    }
    .pending();
    let about_branch = |call: &&Call| call.reason == CallReason::MissingBranch;
    assert_eq!(calls.iter().filter(about_branch).count(), 1, "{calls:?}");
}

#[test]
fn a_goal_is_finished_when_the_work_at_every_depth_is() {
    let reasons = |deepest: Stage| {
        let board = Board::new(vec![
            task("peb-0001", None, "architect", Stage::InProgress),
            task("peb-0002", Some("peb-0001"), "architect", Stage::Fixed),
            task("peb-0003", Some("peb-0002"), "dev", deepest),
        ]);
        let calls = calls(&board, &AgentStatuses::new(), None);
        let goals = calls.into_iter().filter(|call| call.task == Some(id("peb-0001")));
        goals.map(|call| call.reason).collect::<Vec<_>>()
    };
    assert_eq!(reasons(Stage::InProgress), []);
    assert_eq!(reasons(Stage::Fixed), [CallReason::PartsFinished]);
}
