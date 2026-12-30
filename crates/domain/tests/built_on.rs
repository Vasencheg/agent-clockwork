//! What follows from files on other branches, and from work that was sent back.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use std::collections::{BTreeMap, BTreeSet};

use cwk_domain::actor::Actor;
use cwk_domain::agent_status::AgentStatuses;
use cwk_domain::board::Board;
use cwk_domain::call::{CallReason, CallSources};
use cwk_domain::contract::{BuiltOn, Contract, ContractRef, Delivery, Provenance};
use cwk_domain::names::{BranchName, RoleName, TaskId};
use cwk_domain::proposal::ProposalMap;
use cwk_domain::question::{Answer, Audience, MergeRequest, Question};
use cwk_domain::stage::Stage;
use cwk_domain::task::{Step, Task};

fn id(text: &str) -> TaskId {
    TaskId::new(text).unwrap()
}

fn branch(name: &str) -> BranchName {
    BranchName::new(name).unwrap()
}

fn task(name: &str, stage: Stage) -> Task {
    let task = Task::new(id(name), RoleName::new("dev").unwrap(), name);
    Task { stage, ..task }
}

fn beneath(parent: &str, task: Task) -> Task {
    Task { parent: Some(id(parent)), ..task }
}

fn delivery() -> Delivery {
    let provenance = Provenance::Hand { source: "bench".to_string() };
    Delivery { value: "driver.c".to_string(), provenance }
}

/// Finished work on `feat/one` that delivered a file.
fn producer(name: &str) -> Task {
    let mut promise = Contract::from_text("driver:file").unwrap();
    promise.delivery = Some(delivery());
    let step = Step { message: "Write it".to_string(), commit: "a1".to_string() };
    Task {
        branch: Some(branch("feat/one")),
        provides: vec![promise],
        steps: vec![step],
        ..task(name, Stage::Fixed)
    }
}

/// Return the task with that file as what it needs and was built on.
fn built_on(name: &str, source: &str) -> Task {
    let source = ContractRef::from_text(&format!("{source}.driver")).unwrap();
    let used = BuiltOn { source: source.clone(), delivery: delivery(), round: Some(0) };
    Task {
        branch: Some(branch("feat/two")),
        requires: vec![source],
        built_on: vec![used],
        ..task(name, Stage::Fixed)
    }
}

#[test]
fn files_that_a_task_was_begun_with_are_not_asked_for_again() {
    let begun = built_on("peb-2", "peb-1");
    let fresh = Task { built_on: Vec::new(), ..begun.clone() };
    let board = Board::new(vec![producer("peb-1"), begun.clone()]);
    assert!(board.files_from_other_branches(&begun).is_empty());
    assert_eq!(board.files_from_other_branches(&fresh)[0].branch, branch("feat/one"));
}

#[test]
fn finished_work_beneath_a_stuck_goal_brings_no_merge() {
    let goal = Task { branch: Some(branch("feat/one")), ..task("peb-1", Stage::New) };
    let done = beneath("peb-1", task("peb-2", Stage::Fixed));
    let waiting = beneath("peb-1", task("peb-3", Stage::New));
    let leads = |tasks| {
        let waiting = BTreeSet::from([id("peb-3")]);
        Board::new(tasks).can_branch_go_on(&branch("feat/one"), &waiting)
    };
    assert!(!leads(vec![goal.clone(), done, waiting.clone()]));
    let open = beneath("peb-1", task("peb-2", Stage::InProgress));
    assert!(leads(vec![goal, open, waiting]));
}

#[test]
fn work_is_out_of_date_after_its_producer_was_sent_back() {
    let consumer = built_on("peb-2", "peb-1");
    let board = Board::new(vec![producer("peb-1"), consumer.clone()]);
    assert!(!board.is_out_of_date(&consumer));
    // The same value again: it was made anew all the same.
    let redone = Task { sent_back: 1, ..producer("peb-1") };
    let board = Board::new(vec![redone, consumer.clone()]);
    assert!(board.is_out_of_date(&consumer));
}

#[test]
fn two_finished_tasks_that_wait_for_each_other_are_both_shown() {
    let needs = |name: &str, source: &str| {
        let made = producer(name);
        Task { built_on: built_on(name, source).built_on, ..made }
    };
    let (left, right) = (needs("peb-1", "peb-2"), needs("peb-2", "peb-1"));
    let board = Board::new(vec![left.clone(), right.clone()]);
    assert_eq!(board.acceptance_blocker(&left), None);
    assert_eq!(board.acceptance_blocker(&right), None);
    // Where only one waits, the other one comes first.
    let board = Board::new(vec![producer("peb-1"), right.clone()]);
    assert!(board.acceptance_blocker(&right).is_some());
}

#[test]
fn consent_to_a_merge_does_not_outlast_the_work() {
    let merge = MergeRequest {
        branch: branch("feat/one"),
        commit: "a1".to_string(),
        base: branch("main"),
    };
    let answer = Answer {
        text: "Yes".to_string(),
        author: Some(Actor::Person("ann".to_string())),
        is_agreed: true,
    };
    let question = Question {
        text: "Merge?".to_string(),
        audience: Audience::Person,
        merge: Some(merge),
        answer: Some(answer),
    };
    let task = Task { question: Some(question), ..producer("peb-1") };
    let returned = task.moved(Stage::New, "", "Not so").unwrap().task;
    assert_eq!(returned.question, None);
}

#[test]
fn a_goal_waits_for_other_work_only_once_all_beneath_it_is_finished() {
    let waits = |deepest: Stage| {
        let goal = task("peb-1", Stage::Fixed);
        let board = Board::new(vec![
            goal.clone(),
            beneath("peb-1", built_on("peb-2", "peb-9")),
            beneath("peb-1", task("peb-3", Stage::Fixed)),
            beneath("peb-3", task("peb-4", deepest)),
            producer("peb-9"),
        ]);
        board.unaccepted_producers(&goal).is_some()
    };
    assert!(!waits(Stage::InProgress));
    assert!(waits(Stage::Fixed));
}

#[test]
fn outdated_work_is_called_out_once_all_beneath_its_goal_is_finished() {
    let is_called = |deepest: Stage| {
        let board = Board::new(vec![
            task("peb-1", Stage::InProgress),
            beneath("peb-1", built_on("peb-2", "peb-9")),
            beneath("peb-1", task("peb-3", Stage::Fixed)),
            beneath("peb-3", task("peb-4", deepest)),
            Task { sent_back: 1, ..producer("peb-9") },
        ]);
        let sources = CallSources {
            board: &board,
            agents: &AgentStatuses::new(),
            room: None,
            proposals: &ProposalMap::new(),
            blockers: &BTreeMap::new(),
            failed_starts: &BTreeMap::new(),
        };
        sources.pending().iter().any(|call| call.reason == CallReason::OutOfDate)
    };
    assert!(!is_called(Stage::InProgress));
    assert!(is_called(Stage::Fixed));
}
