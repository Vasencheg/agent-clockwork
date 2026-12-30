//! What `cwk answer` does with what a person types, in a terminal of its own.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use std::fs;

use project::Project;

const FIRST: &str = "door/.agent-clockwork/tasks/peb-1.md";

/// An editor that writes this above what is in the file.
fn writes(text: &str) -> String {
    format!("{{ echo '{text}'; cat \"$1\"; }} > \"$1.new\"; mv \"$1.new\" \"$1\"")
}

/// Return a project where peb-1 has a question for the person.
fn asked(name: &str) -> Project {
    let project = Project::new(name);
    let question = ["task", "ask", "--id", "peb-1", "--text", "Which LED?"];
    let output = project.run(&[&question[..], &["--as", "reviewer"]].concat());
    assert!(output.status.success(), "{output:?}");
    project
}

fn left_drafts(project: &Project) -> usize {
    let files = fs::read_dir(&project.top).unwrap().flatten();
    files.filter(|file| file.file_name().to_string_lossy().ends_with(".md")).count()
}

#[test]
fn a_question_is_answered_from_the_editor() {
    let project = asked("answer-text");
    let shown = project.type_at(&["answer"], "x\na\n", &writes("Green."));
    assert!(shown.contains("Which LED?"), "{shown}");
    assert!(shown.contains("'x' is not one of them."), "{shown}");
    assert!(project.read(FIRST).contains(r#""answer": "Green.""#));
    assert_eq!(left_drafts(&project), 0);
    let shown = project.type_at(&["answer"], "", "true");
    assert!(shown.contains("no questions and no finished work"), "{shown}");

    // It can be put right by name.
    let named = ["answer", "--id", "peb-1"];
    let shown = project.type_at(&named, "a\n", &writes("Red."));
    assert!(shown.contains("already answered"), "{shown}");
    assert!(project.read(FIRST).contains(r#""answer": "Red.""#));
}

#[test]
fn what_cannot_be_sent_is_kept_in_its_file() {
    let project = asked("answer-kept");
    let before = project.read(FIRST);
    let editors = [
        (format!("{}; exit 3", writes("Green.")), "ended with code 3"),
        (format!("{}; kill -9 $$", writes("Green.")), "ended with code 137"),
        (format!("{}; echo more >> \"$1\"", writes("Green.")), "was changed"),
        ("echo more >> \"$1\"".to_string(), "was changed"),
        // The file is there and is no text.
        ("rm \"$1\"; mkdir \"$1\"".to_string(), "cannot be read"),
    ];
    for (place, (editor, because)) in editors.iter().enumerate() {
        let shown = project.type_at(&["answer"], "a\n", editor);
        assert!(shown.contains(because), "{shown}");
        assert_eq!(left_drafts(&project), place + 1);
    }
    for editor in ["true", "exit 1", "rm \"$1\""] {
        let shown = project.type_at(&["answer"], "a\n", editor);
        assert!(shown.contains("skipped"), "{shown}");
        assert_eq!(left_drafts(&project), editors.len());
    }
    assert_eq!(project.read(FIRST), before);
}

#[test]
fn an_answer_to_what_has_changed_meanwhile_is_not_recorded() {
    let project = asked("answer-meanwhile");
    let other = "\"$CWK\" task answer --id peb-1 --text Blue.";
    let editor = format!("{}; {other} > /dev/null", writes("Green."));
    let shown = project.type_at(&["answer"], "a\n", &editor);
    assert!(shown.contains("changed while you were reading it"), "{shown}");
    assert!(shown.contains("your text is kept in"), "{shown}");
    assert!(project.read(FIRST).contains(r#""answer": "Blue.""#));
    assert_eq!(left_drafts(&project), 1);
}

#[test]
fn finished_work_is_accepted_or_sent_back() {
    let project = Project::new("answer-judge");
    project.change(FIRST, r#""new""#, r#""fixed""#);
    let shown = project.type_at(&["answer"], "d\n\n", "true");
    assert!(shown.contains("reviewer finished \"Door\""), "{shown}");
    assert!(shown.contains("no report"), "{shown}");
    assert!(shown.contains("feat/one is not in git"), "{shown}");
    assert_eq!(shown.matches("[a] accept").count(), 2, "{shown}");

    let shown = project.type_at(&["answer"], "b\n", &writes("Too slow."));
    assert!(shown.contains("fixed → new"), "{shown}");
    assert!(project.read(FIRST).contains("Too slow."));
    assert!(project.read(FIRST).contains(r#""stage": "new""#));
    project.change(FIRST, r#""new""#, r#""fixed""#);
    project.type_at(&["answer"], "a\n", "true");
    assert!(project.read(FIRST).contains(r#""stage": "closed""#));
}

#[test]
fn a_merge_is_agreed_with_one_letter_and_refused_with_a_reason() {
    let project = Project::new("answer-merge");
    let question = r#""question": {"text": "Merge?", "to": null, "merge": {
        "branch": "feat/one", "commit": "abc1234", "into": "main"}}, "kind""#;
    project.change(FIRST, r#""kind""#, question);
    let shown = project.type_at(&["answer"], "a\n", "true");
    assert!(shown.contains("feat/one at abc1234 into main"), "{shown}");
    assert!(project.read(FIRST).contains(r#""agreed": true"#));
    project.type_at(&["answer", "--id", "peb-1"], "b\n", &writes("Not yet."));
    let task = project.read(FIRST);
    assert!(task.contains(r#""agreed": false"#) && task.contains("Not yet."), "{task}");
}

#[test]
fn the_walk_goes_on_after_a_skip_and_ends_at_q() {
    let project = Project::new("answer-walk");
    for id in ["peb-1", "peb-2"] {
        let task = format!("door/.agent-clockwork/tasks/{id}.md");
        project.change(&task, r#""new""#, r#""fixed""#);
    }
    let shown = project.type_at(&["answer"], "\na\n", "true");
    assert!(shown.contains("skipped, it still waits."), "{shown}");
    assert!(project.read(FIRST).contains("fixed"));
    assert!(project.read("door/.agent-clockwork/tasks/peb-2.md").contains("closed"));
    project.change("door/.agent-clockwork/tasks/peb-2.md", "closed", "fixed");
    let shown = project.type_at(&["answer"], "q\na\n", "true");
    assert!(shown.contains("stopped. The rest still waits"), "{shown}");
    assert!(project.read(FIRST).contains("fixed"));
    let shown = project.type_at(&["answer"], "\u{3}", "true");
    assert!(shown.contains("stopped. The rest still waits"), "{shown}");
    assert!(project.read("door/.agent-clockwork/tasks/peb-2.md").contains("fixed"));
}

#[test]
fn only_a_person_at_a_terminal_can_answer() {
    let project = asked("answer-who");
    let refusal = String::from_utf8(project.run(&["answer"]).stderr).unwrap();
    assert!(refusal.contains("needs a terminal"), "{refusal}");
    let agent = project.type_at(&["answer", "--as", "architect"], "a\n", "true");
    assert!(agent.contains("only the person who was asked"), "{agent}");
    let other = project.type_at(&["answer", "--id", "peb-2"], "a\n", "true");
    assert!(other.contains("peb-2 has no question to answer"), "{other}");
}

#[test]
fn a_question_to_the_planner_in_the_room_is_not_for_the_person() {
    let project = Project::new("answer-room");
    assert!(project.run(&["room"]).status.success());
    let room = project.read("door/.agent-clockwork/room.json");
    let id = room.split("\"id\": \"").nth(1).unwrap().split('"').next().unwrap();
    project.set_terminal(id, "working");
    let question = ["task", "ask", "--id", "peb-1", "--text", "Which?"];
    let to = ["--to", "architect", "--as", "reviewer"];
    assert!(project.run(&[&question[..], &to].concat()).status.success());
    let shown = project.type_at(&["answer"], "", "true");
    assert!(shown.contains("no questions and no finished work"), "{shown}");
}
