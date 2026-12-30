//! What a task needs to be handed over, and what a goal gets from the work beneath it.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod stand;

use std::collections::BTreeSet;

use cwk_domain::change::Change;
use cwk_domain::contract::{
    Contract, ContractRef, Delivery, PathKind, Provenance, ProvenanceKind,
};
use cwk_domain::failure::{Failure, Result};
use cwk_domain::handoff::Handover;
use cwk_domain::names::{BranchName, ContractName, RoleName};
use cwk_domain::question::{Answer, Audience, Question};
use cwk_domain::resource::ExternalUsage;
use cwk_domain::stage::Stage;
use cwk_domain::task::{Halt, HaltKind, Step, Task};
use cwk_operations::delivery::{self, HandedOverFiles};
use cwk_operations::running::Surroundings;
use cwk_operations::{Situation, planning, running, values};

use stand::{agent, id, on, person, task};

/// Return work in progress with these promises, as in `fw:file`.
fn work(id: &str, promises: &[&str]) -> Task {
    let provides = promises.iter().map(|text| Contract::from_text(text).unwrap());
    Task { provides: provides.collect(), ..task(id, "dev", Stage::InProgress) }
}

/// Return the values, as in `fw=a.c`, that a person made.
fn given(values: &[&str]) -> Handover {
    let pair = |text: &&str| {
        let (name, value) = text.split_once('=').unwrap();
        (ContractName::new(name).unwrap(), value.to_string())
    };
    Handover {
        report: "Done".to_string(),
        deliveries: values.iter().map(pair).collect(),
        made: Some(ProvenanceKind::Hand),
        source: "ann".to_string(),
        ..Handover::default()
    }
}

fn hand_off(tasks: Vec<Task>, which: &str, handover: &Handover) -> Result<Change> {
    let files = HandedOverFiles::default();
    let act = |situation: &Situation| {
        delivery::hand_off(&id(which), handover, &files, None, situation)
    };
    on(tasks, &person(), act)
}

fn step(commit: &str) -> Step {
    Step { message: "x".to_string(), commit: commit.to_string() }
}

/// Return the task as handed over with a value for its only promise.
fn finished(task: Task, value: &str) -> Task {
    let name = task.provides[0].name.clone();
    let provenance = Provenance::Hand { source: "ann".to_string() };
    let delivery = Delivery { value: value.to_string(), provenance };
    Task { stage: Stage::Fixed, ..task.with_delivery(&name, delivery) }
}

#[test]
fn code_is_delivered_with_its_last_commit() {
    let mut task = work("peb-1", &["n:int"]);
    let by_code = Handover { made: Some(ProvenanceKind::Code), ..given(&["n= 0x1F "]) };
    let refusal = hand_off(vec![task.clone()], "peb-1", &by_code).unwrap_err();
    assert!(refusal.because.starts_with("peb-1 has no checkpoint"));

    task.steps = vec![step("aaa"), step("bbb")];
    let change = hand_off(vec![task], "peb-1", &by_code).unwrap();
    let delivery = change.tasks[0].provides[0].delivery.clone().unwrap();
    let source = "ann".to_string();
    let provenance = Provenance::Code { source, commit: "bbb".to_string() };
    assert_eq!(delivery, Delivery { value: "0x1F".to_string(), provenance });
    assert_eq!(change.tasks[0].stage, Stage::Fixed);
}

#[test]
fn the_origin_of_a_value_is_not_guessed() {
    let refusal_of = |handover: Handover| {
        let tasks = vec![work("peb-1", &["n:int"])];
        hand_off(tasks, "peb-1", &handover).unwrap_err().because
    };
    let without_how = Handover { made: None, ..given(&["n=1"]) };
    assert!(
        refusal_of(without_how).starts_with("it is not said how the values were made")
    );
    for source in ["", " \n"].map(str::to_string) {
        let without_source = Handover { source, ..given(&["n=1"]) };
        assert!(
            refusal_of(without_source)
                .starts_with("it is not said where the values came from")
        );
    }
    assert!(refusal_of(given(&["m=1"])).starts_with("peb-1 did not promise m."));
}

#[test]
fn a_goal_gets_what_is_delivered_beneath_it() {
    let goal = work("peb-1", &["ok:string", "fw:string"]);
    let mut child = finished(work("peb-2", &["fw:string"]), "a.c");
    child.parent = Some(goal.id.clone());
    child.sent_back = 2;
    let change = hand_off(vec![goal, child], "peb-1", &given(&["ok=yes"])).unwrap();
    let goal = &change.tasks[0];
    assert_eq!(goal.provides[1].delivery.as_ref().unwrap().value, "a.c");
    let used = &goal.built_on[0];
    assert_eq!((used.source.to_string(), used.round), ("peb-2.fw".into(), Some(2)));
}

#[test]
fn a_goal_does_not_take_a_value_of_another_type() {
    let goal = work("peb-1", &["fw:file"]);
    let mut child = finished(work("peb-2", &["fw:string"]), "a.c");
    child.parent = Some(goal.id.clone());
    let refusal = hand_off(vec![goal, child], "peb-1", &given(&[])).unwrap_err();
    assert_eq!(
        refusal.because,
        "peb-1 promised fw as file, and peb-2 delivered it as string. Deliver it for \
         peb-1 as file."
    );
}

#[test]
fn a_promise_that_nobody_beneath_keeps_is_named() {
    let goal = work("peb-1", &["fw:string"]);
    let child =
        Task { parent: Some(goal.id.clone()), ..task("peb-2", "dev", Stage::Fixed) };
    let given_up = Task {
        parent: Some(goal.id.clone()),
        stage: Stage::Abandoned,
        ..work("peb-3", &["fw:string"])
    };
    let refusal_of = |tasks| hand_off(tasks, "peb-1", &given(&[])).unwrap_err().because;
    let nobody = refusal_of(vec![goal.clone(), child.clone()]);
    assert!(nobody.ends_with("Add a task that promises it."));
    let abandoned = refusal_of(vec![goal, child, given_up]);
    assert!(abandoned.contains("It was promised by peb-3, which was abandoned"));
}

#[test]
fn a_goal_waits_for_the_work_beneath_it() {
    let goal = work("peb-1", &[]);
    let child = Task { parent: Some(goal.id.clone()), ..work("peb-2", &[]) };
    let refusal = hand_off(vec![goal, child], "peb-1", &given(&[])).unwrap_err();
    assert!(
        refusal.because.starts_with("peb-1 has unfinished tasks beneath it: peb-2")
    );
}

#[test]
fn work_that_is_not_under_way_is_not_handed_over() {
    let reason = "wait".to_string();
    let halt = Halt { kind: HaltKind::Escalation, reason };
    let stopped = Task { stopped_by: Some(halt), ..work("peb-1", &[]) };
    let refusal_of = |task| hand_off(vec![task], "peb-1", &given(&[])).unwrap_err();
    assert!(refusal_of(stopped).because.starts_with("peb-1 is stopped: wait."));
    let new = task("peb-1", "dev", Stage::New);
    assert!(refusal_of(new).because.starts_with("peb-1 is new"));
}

#[test]
fn work_with_an_open_question_is_not_handed_over() {
    let mut task = work("peb-1", &[]);
    let answer = Answer { text: "Left".to_string(), author: None, is_agreed: false };
    let mut question = Question {
        text: "Left or right?".to_string(),
        audience: Audience::Person,
        merge: None,
        answer: None,
    };
    task.question = Some(question.clone());
    let refusal = hand_off(vec![task.clone()], "peb-1", &given(&[])).unwrap_err();
    assert!(refusal.because.contains("a question that is not answered"), "{refusal}");
    let abandoned = Task { stage: Stage::Abandoned, ..task.clone() };
    let refusal = hand_off(vec![abandoned], "peb-1", &given(&[])).unwrap_err();
    assert!(!refusal.because.contains("answer"), "{refusal}");
    question.answer = Some(answer);
    task.question = Some(question);
    assert!(hand_off(vec![task], "peb-1", &given(&[])).is_ok());
}

#[test]
fn files_that_are_not_committed_are_named() {
    let uncommitted = vec!["a.c".to_string(), "b.c".to_string()];
    let files = HandedOverFiles { uncommitted, ..HandedOverFiles::default() };
    let refusal_with = |files: &HandedOverFiles| {
        let act = |situation: &Situation| {
            delivery::hand_off(&id("peb-1"), &given(&[]), files, None, situation)
        };
        on(vec![work("peb-1", &[])], &person(), act).unwrap_err().because
    };
    assert!(refusal_with(&files).starts_with("not committed: a.c, b.c."));
    let misplaced = Some(Failure::new("elsewhere"));
    assert_eq!(refusal_with(&HandedOverFiles { misplaced, ..files }), "elsewhere");
}

#[test]
fn work_in_the_room_begins_with_its_goals() {
    let goal = task("peb-1", "architect", Stage::New);
    let part = |needs: Vec<ContractRef>| Task {
        parent: Some(goal.id.clone()),
        requires: needs,
        ..task("peb-2", "architect", Stage::New)
    };
    let room = RoleName::new("architect").unwrap();
    let files = HandedOverFiles::default();
    let act = |situation: &Situation| {
        delivery::hand_off(&id("peb-2"), &given(&[]), &files, Some(&room), situation)
    };
    let actor = agent("architect");
    let change = on(vec![goal.clone(), part(vec![])], &actor, act).unwrap();
    let stages: Vec<_> =
        change.tasks.iter().map(|task| (task.id.to_string(), task.stage)).collect();
    let expected = [("peb-2", Stage::Fixed), ("peb-1", Stage::InProgress)];
    assert_eq!(stages, expected.map(|(id, stage)| (id.to_string(), stage)));

    let waiting = part(vec![ContractRef::from_text("peb-9.x").unwrap()]);
    let refusal = on(vec![goal, waiting], &actor, act).unwrap_err();
    assert_eq!(refusal.because, "peb-2 is not ready to start.");
}

#[test]
fn a_value_has_to_be_of_its_type() {
    let paths =
        [("a.c".to_string(), PathKind::File), ("sub".to_string(), PathKind::Folder)];
    let is_accepted = |promise: &str, value: &str| {
        let contract = Contract::from_text(&format!("x:{promise}")).unwrap();
        values::check(&contract.name, value, contract.kind, &paths).is_ok()
    };
    let accepted = [
        ("int", "-3"),
        ("int", "1_000"),
        ("int", "0x_1F"),
        ("bool", "TRUE"),
        ("verdict", " pass "),
        ("file", "a.c"),
        ("dir", "sub"),
        ("url", "https://host/a"),
        ("url", "file:///a"),
        ("json", "{\"a\": 1}"),
        ("list[int]", "1, 2"),
        ("list[int]", "1, 2,"),
        ("list[int]", "[1, \"2\"]"),
        ("list[json]", "[]"),
    ];
    for (promise, value) in accepted {
        assert!(is_accepted(promise, value), "{promise} {value}");
    }
    let refused = [
        ("int", "1.5"),
        ("int", "1__0"),
        ("int", "0x"),
        ("bool", "yes"),
        ("verdict", "Pass"),
        ("file", "sub"),
        ("file", "gone"),
        ("dir", "a.c"),
        ("url", "host/a"),
        ("url", "http:///a"),
        ("url", "http://a b"),
        ("json", "nul"),
        ("string", " "),
        ("list[int]", "1,,2"),
        ("list[json]", "1"),
    ];
    for (promise, value) in refused {
        assert!(!is_accepted(promise, value), "{promise} {value}");
    }
}

#[test]
fn a_checkpoint_is_for_work_that_is_under_way() {
    let record = |task: Task, actor| {
        let act = |situation: &Situation| {
            running::record_step(&id("peb-1"), step("aaa"), None, situation)
        };
        on(vec![task], &actor, act)
    };
    let change = record(work("peb-1", &[]), agent("dev")).unwrap();
    assert_eq!(change.tasks[0].steps, vec![step("aaa")]);
    assert!(record(work("peb-1", &[]), agent("architect")).is_err());
    let new = task("peb-1", "dev", Stage::New);
    assert!(record(new.clone(), agent("dev")).is_err());
    // It was put back while its agent worked.
    let put_back = Task { agent_started: true, ..new };
    assert!(record(put_back, agent("dev")).is_ok());
}

#[test]
fn a_branch_with_the_work_of_others_is_not_renamed() {
    let branch = |name| Some(BranchName::new(name).unwrap());
    let begun = Task { branch: branch("feat/a"), ..work("peb-1", &[]) };
    let begun = Task { agent_started: true, ..begun };
    let other = Task { branch: branch("feat/a"), ..task("peb-2", "dev", Stage::Fixed) };
    let rename = |tasks| {
        let new = BranchName::new("feat/b").unwrap();
        let act = |situation: &Situation| {
            planning::name_branch(&id("peb-1"), &new, situation)
        };
        on(tasks, &person(), act)
    };
    let refusal = rename(vec![begun.clone(), other.clone()]).unwrap_err();
    assert_eq!(
        refusal.because,
        "feat/a is the branch of peb-2 too, so it is not renamed."
    );
    let given_up = Task { stage: Stage::Abandoned, ..other.clone() };
    let change = rename(vec![begun, given_up]).unwrap();
    assert_eq!(change.tasks[0].branch, branch("feat/b"));
    // Nothing is in git before work begins.
    let new = Task { branch: branch("feat/a"), ..task("peb-1", "dev", Stage::New) };
    assert!(rename(vec![new, other]).is_ok());
}

#[test]
fn a_whole_number_in_a_list_may_be_long() {
    let list = Contract::from_text("n:list[int]").unwrap();
    let check = |value| values::check(&list.name, value, list.kind, &[]);
    assert!(check("[123456789012345678901234567890, 2]").is_ok());
    assert!(check("[1.5]").is_err());
}

#[test]
fn no_task_is_added_beneath_an_abandoned_goal() {
    let goal = task("peb-1", "architect", Stage::Abandoned);
    let goal = Task { branch: Some(BranchName::new("feat/a").unwrap()), ..goal };
    let part = task("peb-2", "dev", Stage::New);
    let part = Task { parent: Some(goal.id.clone()), ..part };
    let base = BranchName::new("main").unwrap();
    let act =
        |situation: &Situation| planning::new(part.clone(), &base, Ok(()), situation);
    let refusal = on(vec![goal], &person(), act).unwrap_err();
    assert!(refusal.because.contains("which was abandoned"), "{}", refusal.because);
}

#[test]
fn no_task_works_on_the_main_branch() {
    let base = BranchName::new("main").unwrap();
    let work = task("peb-1", "dev", Stage::New);
    let work = Task { branch: Some(base.clone()), ..work };
    let act =
        |situation: &Situation| planning::new(work.clone(), &base, Ok(()), situation);
    let refusal = on(vec![], &person(), act).unwrap_err();
    assert!(refusal.because.starts_with("no branch is named"), "{}", refusal.because);
}

#[test]
fn a_goal_begins_with_the_first_task_that_is_started_beneath_it() {
    let part = Task { parent: Some(id("peb-1")), ..task("peb-2", "dev", Stage::New) };
    let tasks = vec![task("peb-1", "architect", Stage::New), part];
    let surroundings = Surroundings {
        room: None,
        released: &BTreeSet::new(),
        external_usage: &ExternalUsage::default(),
        worktree_pool: None,
        blocker: None,
    };
    let start =
        |situation: &Situation| running::start(&id("peb-2"), &surroundings, situation);
    let begun = on(tasks, &person(), start).unwrap();
    let stages = begun.tasks.iter().map(|task| (task.id.to_string(), task.stage));
    let expected = ["peb-2", "peb-1"].map(|id| (id.to_string(), Stage::InProgress));
    assert_eq!(stages.collect::<Vec<_>>(), expected);
}
