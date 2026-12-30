//! Who can accept work, what goes with it, and what happens to work that comes back.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod stand;

use cwk_domain::contract::{BuiltOn, Contract, ContractRef, Delivery, Provenance};
use cwk_domain::handoff::Acceptance;
use cwk_domain::stage::Stage;
use cwk_domain::task::{Halt, HaltKind, Task};
use cwk_operations::{Situation, check_unchanged, planning, review};

use stand::{agent, id, on, person, task};

/// Return a finished goal with a finished check beneath it.
fn goal_with_check(verdict: &str) -> Vec<Task> {
    let goal = task("peb-1", "architect", Stage::Fixed);
    let mut check = task("peb-2", "dev", Stage::Fixed);
    check.parent = Some(goal.id.clone());
    let mut promise = Contract::from_text("ok:verdict").unwrap();
    promise.delivery = Some(Delivery {
        value: verdict.to_string(),
        provenance: Provenance::Hand { source: "bench".to_string() },
    });
    check.provides.push(promise);
    vec![goal, check]
}

#[test]
fn a_goal_is_accepted_with_all_beneath_it() {
    let act =
        |situation: &Situation| review::accept(&id("peb-1"), "Good", "", situation);
    let change = on(goal_with_check("pass"), &person(), act).unwrap();
    let closed = change.tasks.iter().filter(|task| task.stage == Stage::Closed).count();
    assert_eq!(closed, 2);
}

#[test]
fn a_failed_check_beneath_a_goal_needs_a_reason() {
    let accept = |despite: &str| {
        let act = |situation: &Situation| {
            review::accept(&id("peb-1"), "Good", despite, situation)
        };
        on(goal_with_check("fail"), &person(), act)
    };
    let refusal = accept("").unwrap_err();
    assert!(refusal.because.starts_with("peb-2 did not pass"));
    assert!(accept("It is known").is_ok());
}

#[test]
fn no_role_accepts_its_own_work() {
    let act =
        |situation: &Situation| review::accept(&id("peb-1"), "Good", "", situation);
    let refusal = on(goal_with_check("pass"), &agent("architect"), act).unwrap_err();
    assert!(refusal.because.starts_with("peb-1 is architect's own work"));
}

#[test]
fn no_role_accepts_its_own_work_with_the_goal_above_it() {
    let accept = |stage| {
        let mut tasks = goal_with_check("pass");
        tasks[0].role = task("peb-9", "dev", Stage::New).role;
        tasks[1].role = task("peb-9", "architect", Stage::New).role;
        tasks[1].stage = stage;
        let act =
            |situation: &Situation| review::accept(&id("peb-1"), "Good", "", situation);
        on(tasks, &agent("architect"), act)
    };
    let refusal = accept(Stage::Fixed).unwrap_err();
    assert!(refusal.because.starts_with("peb-2 beneath peb-1 is architect's own work"));
    // Another planner accepted it before.
    assert!(accept(Stage::Closed).is_ok());
}

#[test]
fn a_reason_for_a_failed_check_is_no_report() {
    let act =
        |situation: &Situation| review::accept(&id("peb-1"), " ", "Known", situation);
    let refusal = on(goal_with_check("fail"), &person(), act).unwrap_err();
    assert!(refusal.because.contains("needs a report"), "{refusal}");
}

#[test]
fn a_goal_waits_for_work_that_came_back_two_levels_beneath() {
    let mut tasks = goal_with_check("pass");
    let mut returned = task("peb-3", "dev", Stage::New);
    returned.parent = Some(id("peb-2"));
    tasks.push(returned);
    let accept =
        |situation: &Situation| review::accept(&id("peb-1"), "Good", "", situation);
    let refusal = on(tasks.clone(), &person(), accept).unwrap_err();
    assert!(refusal.because.contains("peb-3"), "{refusal}");
    let abandon =
        |situation: &Situation| planning::abandon(&id("peb-1"), "No", situation);
    let refusal = on(tasks, &person(), abandon).unwrap_err();
    assert!(refusal.because.contains("peb-3"), "{refusal}");
}

#[test]
fn work_that_comes_back_delivers_nothing() {
    let act =
        |situation: &Situation| review::send_back(&id("peb-2"), "Not so", situation);
    let change = on(goal_with_check("pass"), &person(), act).unwrap();
    let task = &change.tasks[0];
    assert_eq!((task.stage, task.sent_back), (Stage::New, 1));
    assert_eq!(task.provides[0].delivery, None);
    assert_eq!(task.why_returned(), "Not so");
}

#[test]
fn the_fourth_return_stops_the_task() {
    let send_back = |count| {
        let returned = Task { sent_back: count, ..task("peb-1", "dev", Stage::Fixed) };
        let act =
            |situation: &Situation| review::send_back(&id("peb-1"), "No", situation);
        on(vec![returned], &person(), act).unwrap().tasks.remove(0)
    };
    assert!(send_back(2).stopped_by.is_none());
    let halt = send_back(3).stopped_by.unwrap();
    assert!(halt.reason.contains("for the fourth time"));
}

#[test]
fn a_goal_with_open_work_is_not_abandoned() {
    let mut tasks = goal_with_check("pass");
    tasks[1].stage = Stage::InProgress;
    let act =
        |situation: &Situation| planning::abandon(&id("peb-1"), "No need", situation);
    let refusal = on(tasks, &person(), act).unwrap_err();
    assert!(refusal.because.contains("unfinished tasks beneath it: peb-2"));
}

#[test]
fn the_reason_of_a_stop_is_kept_when_a_task_is_abandoned() {
    let halt = Halt { kind: HaltKind::Escalation, reason: "No board".to_string() };
    let stopped =
        Task { stopped_by: Some(halt), ..task("peb-1", "dev", Stage::InProgress) };
    let act =
        |situation: &Situation| planning::abandon(&id("peb-1"), "No need", situation);
    let change = on(vec![stopped], &person(), act).unwrap();
    let brief = &change.tasks[0].brief;
    assert_eq!(brief, "\u{2014} stopped: No board\n\n\u{2014} given up: No need");
}

#[test]
fn a_reason_counts_only_for_the_checks_it_is_about() {
    let accept = |verdict: &str, known: &str| {
        let known = [id(known)];
        let act = |situation: &Situation| {
            review::accept_despite(&id("peb-1"), &known, "It is known", situation)
        };
        on(goal_with_check(verdict), &person(), act)
    };
    assert!(accept("fail", "peb-2").is_ok());
    for (verdict, known) in [("fail", "peb-3"), ("pass", "peb-2")] {
        let refusal = accept(verdict, known).unwrap_err();
        assert!(refusal.because.contains("changed while you were reading it"));
    }
}

#[test]
fn what_was_built_on_other_work_is_accepted_after_it() {
    let mut tasks = goal_with_check("pass");
    let mut later = task("peb-0", "dev", Stage::Fixed);
    later.built_on.push(BuiltOn {
        source: ContractRef {
            task: id("peb-2"),
            name: tasks[1].provides[0].name.clone(),
        },
        delivery: tasks[1].provides[0].delivery.clone().unwrap(),
        round: Some(0),
    });
    tasks.push(later.clone());
    let acceptance = on(tasks.clone(), &person(), |situation: &Situation| {
        review::acceptance(&later, situation)
    });
    let Acceptance::UnacceptedProducers(producers) = acceptance else {
        panic!("{acceptance:?}");
    };
    assert_eq!(producers[0].id, id("peb-2"));
    let ordered = on(tasks, &person(), |situation: &Situation| {
        situation.board.producers_first(vec![id("peb-0"), id("peb-1"), id("peb-0")])
    });
    assert_eq!(ordered, [id("peb-1"), id("peb-0")]);
}

#[test]
fn a_decision_is_refused_if_what_it_is_about_has_changed() {
    let shown = goal_with_check("pass").remove(1);
    let check = |change: fn(&mut Task)| {
        let mut tasks = goal_with_check("pass");
        change(&mut tasks[1]);
        on(tasks, &person(), |situation: &Situation| {
            check_unchanged(&shown, situation.board)
        })
        .is_ok()
    };
    assert!(check(|_| {}));
    assert!(check(|task| task.title.push('!')));
    assert!(!check(|task| task.sent_back = 1));
    assert!(!check(|task| task.stage = Stage::New));
    assert!(!check(|task| task.provides[0].delivery = None));
}
