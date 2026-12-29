//! What becomes of a task whose agent is gone.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod stand;

use cwk_domain::agent_status::AgentStatus;
use cwk_domain::change::Change;
use cwk_domain::failure::Result;
use cwk_domain::stage::Stage;
use cwk_domain::task::Task;
use cwk_operations::recovery::{record_planner_loss, requeue_after_loss};

use stand::{agent, id, on, person, task};

fn lose(task: Task, status: &AgentStatus) -> Result<Change> {
    on(vec![task], &person(), |situation| {
        requeue_after_loss(&id("peb-1"), status, situation)
    })
}

#[test]
fn a_task_without_its_agent_goes_back_to_the_queue() {
    let work = task("peb-1", "dev", Stage::InProgress);
    let change = lose(work, &AgentStatus::NotStarted).unwrap();
    let task = &change.tasks[0];
    assert_eq!((task.stage, task.agents_lost), (Stage::New, 1));
    assert!(task.why_returned().ends_with("The task starts again."));
}

#[test]
fn the_fourth_loss_stops_the_task() {
    let lost = |count| {
        let work = task("peb-1", "dev", Stage::InProgress);
        let work = Task { agents_lost: count, ..work };
        lose(work, &AgentStatus::NotStarted).unwrap().tasks.remove(0)
    };
    assert!(lost(2).stopped_by.is_none());
    let halt = lost(3).stopped_by.unwrap();
    assert!(halt.reason.contains("for the fourth time"), "{}", halt.reason);
}

#[test]
fn work_is_not_given_away_while_its_agent_may_be_there() {
    let because = "hc does not answer".to_string();
    for status in [
        AgentStatus::Starting,
        AgentStatus::Idle { turn: 1 },
        AgentStatus::Unreachable { because },
    ] {
        let refusal = lose(task("peb-1", "dev", Stage::InProgress), &status);
        let refusal = refusal.unwrap_err();
        assert!(refusal.because.starts_with("peb-1 may still have an agent"));
    }
}

#[test]
fn a_goal_goes_on_without_its_planner() {
    let lose = |goal: Task, status: &AgentStatus| {
        let part = task("peb-2", "dev", Stage::InProgress);
        let part = Task { parent: Some(goal.id.clone()), ..part };
        on(vec![goal, part], &agent("architect"), |situation| {
            record_planner_loss(&id("peb-1"), status, situation)
        })
    };
    let ended = AgentStatus::Exited { reason: "exited".to_string(), code: Some(1) };
    let goal = task("peb-1", "architect", Stage::InProgress);
    let change = lose(goal.clone(), &ended).unwrap();
    let task = &change.tasks[0];
    assert_eq!((task.stage, task.agents_lost), (Stage::InProgress, 1));
    // A person can do the planning, so a goal may never have had an agent.
    assert!(lose(goal, &AgentStatus::NotStarted).is_err());
}
