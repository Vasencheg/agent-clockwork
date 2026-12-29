//! Who holds a resource, and what a board tells the others that it holds.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use std::collections::BTreeSet;

use cwk_domain::agent_status::{AgentStatus, AgentStatuses};
use cwk_domain::board::Board;
use cwk_domain::names::{ResourceId, RoleName, TaskId};
use cwk_domain::resource::{ExternalUsage, Holder, Resource};
use cwk_domain::stage::Stage;
use cwk_domain::task::Task;

fn bench() -> ResourceId {
    ResourceId::new("bench").unwrap()
}

fn id(text: &str) -> TaskId {
    TaskId::new(text).unwrap()
}

/// Return a task that takes the bench.
fn task(name: &str, stage: Stage) -> Task {
    let task = Task::new(id(name), RoleName::new("dev").unwrap(), "Measure");
    Task { stage, resources: vec![bench()], ..task }
}

fn resource(capacity: u64) -> Resource {
    let description = String::new();
    Resource { id: bench(), capacity, description, is_of_machine: false }
}

#[test]
fn the_person_and_a_task_in_progress_take_one_each() {
    let board = Board::new(vec![task("doo-1", Stage::InProgress)]);
    let mut others = ExternalUsage::default();
    others.holders.insert(bench(), vec![Holder::Person("a test".to_string())]);
    assert_eq!(board.free_capacity(&resource(3), &others), 1);
    // The number was cut below what is held.
    assert_eq!(board.free_capacity(&resource(1), &others), 0);
}

#[test]
fn a_new_task_holds_nothing_unless_its_agent_works() {
    let board = Board::new(vec![task("doo-1", Stage::New), task("doo-2", Stage::New)]);
    assert!(board.tasks_holding(&bench()).is_empty());
    let agents = AgentStatuses::from([(id("doo-2"), AgentStatus::Starting)]);
    assert_eq!(board.with_live_tasks(&agents).tasks_holding(&bench()), [&id("doo-2")]);
}

#[test]
fn an_answered_task_keeps_its_bench_but_no_slot() {
    let board = Board::new(vec![task("doo-1", Stage::New)]);
    let returning = BTreeSet::from([id("doo-1")]);
    let claims = board.claims(&BTreeSet::new(), &returning);
    assert_eq!(claims.len(), 1);
    assert_eq!((&claims[0].resources, claims[0].takes_slot), (&vec![bench()], false));
}

#[test]
fn a_paused_task_gives_up_its_slot_only() {
    let board = Board::new(vec![task("doo-1", Stage::InProgress)]);
    let released = BTreeSet::from([id("doo-1")]);
    let claims = board.claims(&released, &BTreeSet::new());
    assert_eq!((claims[0].resources.len(), claims[0].takes_slot), (1, false));
}

#[test]
fn a_task_of_a_project_that_is_gone_is_freed_by_the_person() {
    let holder = |is_lost| Holder::Task {
        task: id("ab-1"),
        project: Some("lamp".to_string()),
        is_lost,
    };
    assert_eq!(holder(true).to_string(), "ab-1 in lamp, whose folder is gone");
    assert!(holder(true).is_freed_by_person());
    assert!(!holder(false).is_freed_by_person());
}
