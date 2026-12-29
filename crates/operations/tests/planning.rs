//! What may be put on the board. A task that waits for what never comes may not.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod stand;

use cwk_domain::contract::{Contract, ContractRef};
use cwk_domain::names::BranchName;
use cwk_domain::stage::Stage;
use cwk_domain::task::Task;
use cwk_domain::task_change::TaskEdit;
use cwk_operations::planning;

use stand::{id, on, person, task};

/// Plan a task that needs a contract. The board has peb-1, which promises `driver`.
fn plan(needed: &str) -> Result<(), String> {
    plan_beside(Stage::New, needed)
}

/// Plan it while peb-1 is at that stage.
fn plan_beside(stage: Stage, needed: &str) -> Result<(), String> {
    let producer = Task {
        provides: vec![Contract::from_text("driver:file").unwrap()],
        ..task("peb-1", "dev", stage)
    };
    let planned = Task {
        requires: vec![ContractRef::from_text(needed).unwrap()],
        branch: Some(BranchName::new("feat/door").unwrap()),
        ..task("peb-2", "dev", Stage::New)
    };
    let base = BranchName::new("main").unwrap();
    let planned = on(vec![producer], &person(), |situation| {
        planning::new(planned.clone(), &base, Ok(()), situation)
    });
    planned.map(|_| ()).map_err(|failure| failure.because)
}

#[test]
fn a_task_needs_only_what_another_one_promises() {
    assert_eq!(plan("peb-1.driver"), Ok(()));
    let refusal = plan("peb-1.report").unwrap_err();
    assert_eq!(refusal, "peb-1 does not promise report. It promises: driver.");
    let refusal = plan("peb-9.driver").unwrap_err();
    assert!(refusal.starts_with("peb-9 is not on this board"), "{refusal}");
    let refusal = plan_beside(Stage::Abandoned, "peb-1.driver").unwrap_err();
    assert!(refusal.starts_with("peb-1 was abandoned"), "{refusal}");
    assert_eq!(plan_beside(Stage::Closed, "peb-1.driver"), Ok(()));
}

/// Add to peb-1 the need for what peb-3 delivers after peb-2, and peb-2 after `needed`.
fn edit_with_chain(first: Task, needed: &str) -> Result<(), String> {
    let gives = |id, needed: &str| Task {
        provides: vec![Contract::from_text("driver:file").unwrap()],
        requires: vec![ContractRef::from_text(needed).unwrap()],
        ..task(id, "dev", Stage::New)
    };
    let tasks = vec![first, gives("peb-2", needed), gives("peb-3", "peb-2.driver")];
    let edited = on(tasks, &person(), |situation| {
        let added_needs = vec![ContractRef::from_text("peb-3.driver").unwrap()];
        let edit = TaskEdit { added_needs, ..TaskEdit::default() };
        planning::edit(&id("peb-1"), edit, situation)
    });
    edited.map(|_| ()).map_err(|failure| failure.because)
}

#[test]
fn a_task_does_not_wait_for_what_comes_after_it() {
    let first = task("peb-1", "dev", Stage::New);
    assert_eq!(edit_with_chain(first.clone(), "peb-9.driver"), Ok(()));
    let refusal = edit_with_chain(first, "peb-1.driver").unwrap_err();
    assert!(refusal.starts_with("peb-3.driver is delivered only after"), "{refusal}");
}

#[test]
fn work_that_came_back_is_not_edited() {
    // It was done in the room, so no agent was started on it.
    let first = Task { sent_back: 1, ..task("peb-1", "dev", Stage::New) };
    assert!(edit_with_chain(first, "peb-9.driver").is_err());
}

#[test]
fn accepted_work_is_not_abandoned() {
    let give_up = |stage| {
        on(vec![task("peb-1", "dev", stage)], &person(), |situation| {
            planning::abandon(&id("peb-1"), "Not wanted", situation).is_ok()
        })
    };
    assert!(give_up(Stage::New) && give_up(Stage::Fixed));
    assert!(!give_up(Stage::Closed));
}
