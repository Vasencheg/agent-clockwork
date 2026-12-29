//! In which order the tasks beneath a goal are shown.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use cwk_domain::board::Board;
use cwk_domain::contract::ContractRef;
use cwk_domain::names::{ContractName, RoleName, TaskId};
use cwk_domain::task::Task;

fn task(name: &str, added: i64, producers: &[&str]) -> Task {
    let id = |text: &str| TaskId::new(text).unwrap();
    let need = |producer: &&str| ContractRef {
        task: id(producer),
        name: ContractName::new("code").unwrap(),
    };
    Task {
        added: Some(added),
        requires: producers.iter().map(need).collect(),
        ..Task::new(id(name), RoleName::new("dev").unwrap(), "Work")
    }
}

fn order(tasks: Vec<Task>) -> Vec<String> {
    let board = Board::new(tasks);
    let tops = board.tasks().filter(|task| task.parent.is_none()).collect();
    board.in_work_order(tops).iter().map(|task| task.id.to_string()).collect()
}

#[test]
fn work_comes_after_the_work_that_it_needs() {
    let tasks = vec![
        task("doo-a", 1, &["doo-c"]),
        task("doo-b", 3, &[]),
        task("doo-c", 2, &[]),
    ];
    assert_eq!(order(tasks), ["doo-c", "doo-a", "doo-b"]);
}

#[test]
fn a_goal_comes_after_the_work_that_a_part_of_it_needs() {
    let part = Task {
        parent: Some(TaskId::new("doo-a").unwrap()),
        ..task("doo-part", 4, &["doo-b"])
    };
    let tasks = vec![task("doo-a", 1, &[]), task("doo-b", 2, &[]), part];
    assert_eq!(order(tasks), ["doo-b", "doo-a"]);
}

#[test]
fn tasks_that_wait_for_each_other_are_all_shown() {
    let tasks = vec![task("doo-a", 2, &["doo-b"]), task("doo-b", 1, &["doo-a"])];
    assert_eq!(order(tasks), ["doo-b", "doo-a"]);
}
