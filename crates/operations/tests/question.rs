//! Whom a question goes to, who may answer it, and what an answer or a stop does.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod stand;

use cwk_domain::names::{BranchName, RoleName};
use cwk_domain::question::{Audience, MergeRequest, Question};
use cwk_domain::stage::Stage;
use cwk_domain::task::{Halt, HaltKind, Task};
use cwk_operations::{Situation, question, stop};

use stand::{agent, id, on, person, task};

/// Return a task that asks the person, about a merge if there is a request.
fn asking(merge: Option<MergeRequest>) -> Task {
    let text = "Which?".to_string();
    let question = Question { text, audience: Audience::Person, merge, answer: None };
    Task { question: Some(question), ..task("peb-2", "dev", Stage::InProgress) }
}

fn request() -> MergeRequest {
    MergeRequest {
        branch: BranchName::new("feat/a").unwrap(),
        commit: "abc".to_string(),
        base: BranchName::new("main").unwrap(),
    }
}

/// Ask as the agent on a task that has asked the person `count` times already.
fn ask_again(count: u64, merge: Option<MergeRequest>) -> Audience {
    let goal = task("peb-1", "architect", Stage::InProgress);
    let mut asks = task("peb-2", "dev", Stage::InProgress);
    asks.parent = Some(goal.id.clone());
    asks.questions_to_person = count;
    let to = Some(Audience::Person);
    let change = on(vec![goal, asks], &agent("dev"), |situation| {
        question::ask(
            &id("peb-2"),
            "Which?",
            to.clone(),
            merge.clone(),
            None,
            situation,
        )
    });
    change.unwrap().tasks.remove(0).question.unwrap().audience
}

#[test]
fn a_planner_is_asked_after_the_person_was_asked_twice() {
    let architect = Audience::Role(RoleName::new("architect").unwrap());
    assert_eq!(ask_again(1, None), Audience::Person);
    assert_eq!(ask_again(2, None), architect);
    assert_eq!(ask_again(2, Some(request())), Audience::Person);
}

#[test]
fn no_agent_answers_for_the_person() {
    let act =
        |situation: &Situation| question::answer(&id("peb-2"), "Blue", None, situation);
    let refusal = on(vec![asking(None)], &agent("architect"), act).unwrap_err();
    assert!(refusal.because.ends_with("Only they can answer it."));
}

#[test]
fn a_question_about_a_merge_needs_a_decision() {
    let answer = |agreed| {
        let act = |situation: &Situation| {
            question::answer(&id("peb-2"), "Fine", agreed, situation)
        };
        on(vec![asking(Some(request()))], &person(), act)
    };
    assert!(answer(None).unwrap_err().because.contains("answer yes or no"));
    let answered = answer(Some(true)).unwrap().tasks.remove(0).question.unwrap();
    assert!(answered.answer.unwrap().is_agreed);
}

#[test]
fn an_answer_of_spaces_is_none() {
    let answer = |merge: Option<MergeRequest>, agreed| {
        let act = |situation: &Situation| {
            question::answer(&id("peb-2"), " \n", agreed, situation)
        };
        on(vec![asking(merge)], &person(), act)
    };
    let refusal = answer(None, None).unwrap_err();
    assert_eq!(refusal.because, "the answer on peb-2 is empty.");
    let agreed = answer(Some(request()), Some(true)).unwrap().tasks.remove(0);
    assert_eq!(agreed.question.unwrap().answer.unwrap().text, "Yes, merge it.");
}

#[test]
fn nothing_is_asked_on_finished_work() {
    for stage in [Stage::Fixed, Stage::Closed, Stage::Abandoned] {
        let ask = |situation: &Situation| {
            question::ask(&id("peb-1"), "Which?", None, None, None, situation)
        };
        let refusal = on(vec![task("peb-1", "dev", stage)], &person(), ask);
        assert!(refusal.unwrap_err().because.contains("no one would answer"));
    }
}

#[test]
fn an_answered_task_is_started_again() {
    let act =
        |situation: &Situation| question::answer(&id("peb-2"), "Blue", None, situation);
    let change = on(vec![asking(None)], &person(), act).unwrap();
    assert_eq!(change.tasks[0].stage, Stage::New);
}

#[test]
fn a_goal_stays_in_progress_when_its_stop_is_lifted() {
    let halt = Halt { kind: HaltKind::Escalation, reason: "Wait".to_string() };
    let mut goal = task("peb-1", "architect", Stage::InProgress);
    goal.stopped_by = Some(halt);
    let mut part = task("peb-2", "dev", Stage::New);
    part.parent = Some(goal.id.clone());
    let act = |situation: &Situation| stop::lift(&id("peb-1"), situation);
    let change = on(vec![goal, part], &person(), act).unwrap();
    let task = &change.tasks[0];
    assert_eq!((task.stage, task.stopped_by.is_none()), (Stage::InProgress, true));
}

#[test]
fn stopped_work_stays_where_it_is_until_it_may_go_on() {
    let work = asking(None);
    let act = |situation: &Situation| {
        stop::halt(&id("peb-2"), HaltKind::Escalation, "Wait.", situation)
    };
    let stopped = on(vec![work], &person(), act).unwrap().tasks.remove(0);
    let act = |situation: &Situation| {
        question::answer(&id("peb-2"), "Left.", None, situation)
    };
    let answered = on(vec![stopped], &person(), act).unwrap().tasks.remove(0);
    assert_eq!(answered.stage, Stage::InProgress);
    let act = |situation: &Situation| stop::lift(&id("peb-2"), situation);
    let lifted = on(vec![answered], &person(), act).unwrap().tasks.remove(0);
    assert_eq!(lifted.stage, Stage::New);
}
