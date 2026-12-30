//! What a failed check does to the tasks that need its verdict.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use cwk_domain::board::Board;
use cwk_domain::contract::{Contract, ContractRef, Delivery, Provenance};
use cwk_domain::names::{RoleName, TaskId};
use cwk_domain::readiness::Readiness;
use cwk_domain::stage::Stage;
use cwk_domain::task::Task;

fn task(name: &str) -> Task {
    Task::new(TaskId::new(name).unwrap(), RoleName::new("dev").unwrap(), "Work")
}

/// Return what a merge waits for that needs a review with this verdict.
fn readiness_after(verdict: &str, stage: Stage) -> Readiness {
    let provenance = Provenance::Hand { source: "the code".to_string() };
    let mut result = Contract::from_text("result:verdict").unwrap();
    result.delivery = Some(Delivery { value: verdict.to_string(), provenance });
    let review = Task { stage, provides: vec![result], ..task("doo-0001") };
    let merge = Task { requires: vec![needed()], ..task("doo-0002") };
    let board = Board::new(vec![review, merge.clone()]);
    board.readiness(&merge)
}

fn needed() -> ContractRef {
    ContractRef::from_text("doo-0001.result").unwrap()
}

#[test]
fn a_task_waits_while_the_check_it_needs_has_failed() {
    let waiting = Readiness::Waiting(vec![needed()]);
    assert_eq!(readiness_after("fail", Stage::Fixed), waiting);
    assert_eq!(readiness_after("pass", Stage::Fixed), Readiness::Ready);
}

#[test]
fn an_accepted_failure_lets_the_task_start() {
    assert_eq!(readiness_after("fail", Stage::Closed), Readiness::Ready);
}

#[test]
fn a_failed_check_that_was_abandoned_never_passes() {
    let stranded = Readiness::Stranded(vec![needed()]);
    assert_eq!(readiness_after("fail", Stage::Abandoned), stranded);
}

#[test]
fn work_that_was_given_up_after_its_handover_delivers_nothing() {
    let stranded = Readiness::Stranded(vec![needed()]);
    assert_eq!(readiness_after("pass", Stage::Abandoned), stranded);
}

/// Return whether a planner is told of a failed review beneath a goal at that stage,
/// while other work needs `name` of it.
fn is_failure_awaited(goal: Stage, name: &str) -> (bool, Readiness) {
    let provenance = Provenance::Hand { source: "the code".to_string() };
    let given = |text: &str, value: &str| {
        let mut contract = Contract::from_text(text).unwrap();
        let provenance = provenance.clone();
        contract.delivery = Some(Delivery { value: value.to_string(), provenance });
        contract
    };
    let review = Task {
        stage: Stage::Fixed,
        parent: Some(TaskId::new("doo-0003").unwrap()),
        provides: vec![given("result:verdict", "fail"), given("log:string", "text")],
        ..task("doo-0001")
    };
    let needed = ContractRef::from_text(&format!("doo-0001.{name}")).unwrap();
    let merge = Task { requires: vec![needed], ..task("doo-0002") };
    let goal = Task { stage: goal, ..task("doo-0003") };
    let board = Board::new(vec![review.clone(), merge.clone(), goal]);
    (board.is_failure_awaited(&review), board.readiness(&merge))
}

#[test]
fn only_work_that_needs_the_verdict_waits_for_a_failed_check() {
    let waiting = Readiness::Waiting(vec![needed()]);
    assert_eq!(is_failure_awaited(Stage::Fixed, "result"), (true, waiting));
    assert_eq!(is_failure_awaited(Stage::Fixed, "log"), (false, Readiness::Ready));
}

#[test]
fn a_failed_check_beneath_an_abandoned_goal_never_passes() {
    let (_, readiness) = is_failure_awaited(Stage::Abandoned, "result");
    assert_eq!(readiness, Readiness::Stranded(vec![needed()]));
}
