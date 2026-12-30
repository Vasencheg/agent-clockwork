//! What `cwk room` does: whose room it is, its agent, and its conversation.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use std::fs;

use project::Project;

const ROOM: &str = "door/.agent-clockwork/room.json";

/// Return the value of a field in the file of the room.
fn field(project: &Project, name: &str) -> String {
    let text = project.read(ROOM);
    let rest = text.split(&format!("\"{name}\": \"")).nth(1).unwrap_or_default();
    rest.split('"').next().unwrap_or_default().to_string()
}

fn enter(project: &Project, options: &[&str]) -> String {
    let output = project.run(&[&["room"], options].concat());
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn refusal(project: &Project, options: &[&str]) -> String {
    let output = project.run(&[&["room"], options].concat());
    assert!(!output.status.success(), "{output:?}");
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn a_room_is_made_with_the_planner_in_it() {
    let project = Project::new("room-first");
    let printed = enter(&project, &[]);
    assert!(printed.contains("architect is in the room"), "{printed}");
    let id = field(&project, "id");
    assert!(id.starts_with("room-"), "{id}");
    assert_eq!(project.started_with("--name"), Some(id.clone()));
    assert_eq!(project.started_with("--session-id"), Some(field(&project, "name")));
    let started = project.read("started");
    assert!(started.contains(&format!("CWK_ROOM={id}\n")), "{started}");
    assert!(started.contains("CWK_TASK_ID=\n"), "{started}");
    assert!(started.contains("The person has just come in."), "{started}");
    assert!(
        project
            .read("door/.agent-clockwork/journal.jsonl")
            .contains("the person came in")
    );
    // The person sits in front of it, so it may ask in its window.
    assert_eq!(project.started_with("--disallowed-tools"), None);
}

#[test]
fn the_agent_that_is_there_is_left_alone() {
    let project = Project::new("room-there");
    enter(&project, &[]);
    fs::remove_file(project.top.join("started")).unwrap();
    for state in ["working", "idle", "blocked", "error"] {
        project.set_terminal(&field(&project, "id"), state);
        enter(&project, &[]);
        assert_eq!(project.read("started") + &project.read("said"), "", "{state}");
    }
}

#[test]
fn the_conversation_goes_on_unless_a_new_one_is_asked_for() {
    let project = Project::new("room-again");
    enter(&project, &[]);
    let (id, first) = (field(&project, "id"), field(&project, "name"));
    enter(&project, &[]);
    assert_eq!(project.started_with("--resume"), Some(first.clone()));
    // It knows its rules.
    assert!(!project.read("started").contains("# Rules for every role"));

    project.change(ROOM, &field(&project, "rules"), "older");
    enter(&project, &[]);
    assert_eq!(project.started_with("--resume"), Some(first.clone()));
    assert!(project.read("started").contains("# Rules for every role"));

    project.set_terminal(&id, "working");
    let refusal = refusal(&project, &["--fresh"]);
    assert!(refusal.contains("the agent in the room is busy"), "{refusal}");
    project.set_terminal(&id, "idle");
    enter(&project, &["--fresh"]);
    assert_eq!(project.read("said"), "killed\n");
    assert_eq!(project.started_with("--resume"), None);
    assert_ne!(field(&project, "name"), first);
    assert_eq!(field(&project, "id"), id);
}

#[test]
fn a_failed_start_leaves_the_room_as_it_was() {
    let project = Project::new("room-failed");
    project.write("full", "");
    assert!(refusal(&project, &[]).contains("full"));
    assert!(!project.top.join(ROOM).exists());
    fs::remove_file(project.top.join("full")).unwrap();
    enter(&project, &[]);
    let before = project.read(ROOM);
    project.write("full", "");
    assert!(refusal(&project, &["--fresh"]).contains("full"));
    assert_eq!(project.read(ROOM), before);

    // What a hook has written meanwhile stays.
    let room = project.top.join(ROOM);
    project.write(
        "meanwhile",
        &format!("echo >> {0}; sed -i 's/claude/agy/' {0}", room.display()),
    );
    refusal(&project, &["--fresh"]);
    assert_eq!(field(&project, "with"), "agy");
}

#[test]
fn only_a_person_opens_it_and_only_a_planner_gets_it() {
    let project = Project::new("room-whose");
    let agent = refusal(&project, &["--as", "architect"]);
    assert!(agent.contains("only a person may open the room"), "{agent}");
    let worker = refusal(&project, &["--role", "reviewer"]);
    assert!(worker.contains("reviewer does not plan here"), "{worker}");
    enter(&project, &["--role", "architect"]);

    fs::create_dir_all(project.door.join(".agent-clockwork/roles")).unwrap();
    let fields = r#""name": "lead", "plans": true, "flow": "cwk-flow-architect""#;
    let lead = format!("---\n{{{fields}}}\n---\nLead.\n");
    project.write("door/.agent-clockwork/roles/lead.md", &lead);
    let taken = refusal(&project, &["--role", "lead"]);
    assert!(taken.contains("the room belongs to architect"), "{taken}");

    // Its role does not plan any more, or is gone, so another one has to be named.
    let architect = format!("---\n{{{}}}\n---\n", r#""name": "architect""#);
    project.write("door/.agent-clockwork/roles/architect.md", &architect);
    let demoted = refusal(&project, &[]);
    assert!(demoted.contains("architect, and that role does not plan"), "{demoted}");
    fs::remove_file(project.door.join(".agent-clockwork/roles/architect.md")).unwrap();
    let (id, first) = (field(&project, "id"), field(&project, "name"));
    project.change(ROOM, "architect", "gone");
    let gone = refusal(&project, &[]);
    assert!(gone.contains("cwk room --role <role>"), "{gone}");
    project.set_terminal(&id, "idle");
    enter(&project, &["--role", "lead"]);
    assert_eq!(project.read("said"), "killed\n");
    assert_eq!((field(&project, "role"), field(&project, "id")), ("lead".into(), id));
    assert_ne!(field(&project, "name"), first);

    fs::remove_file(project.top.join(ROOM)).unwrap();
    let several = refusal(&project, &[]);
    assert!(
        several.contains("2 roles plan on this board: architect, lead"),
        "{several}"
    );
}

#[test]
fn a_terminal_of_a_task_is_opened_only_if_an_agent_has_it() {
    let project = Project::new("room-task");
    let none = refusal(&project, &["--id", "peb-1"]);
    assert!(none.contains("no agent is running on peb-1"), "{none}");
    project.set_terminal("peb-1", "idle");
    assert!(enter(&project, &["--id", "peb-1"]).contains("an agent is running"));
    let agent = refusal(&project, &["--id", "peb-1", "--as", "reviewer"]);
    assert!(agent.contains("only a person"), "{agent}");
    let output = project.type_at(&["room", "--id", "peb-1"], "", "true");
    assert_eq!(output.trim(), "attached to peb-1");
    project.change("door/.agent-clockwork/settings.toml", "herdr-core", "process");
    let without = refusal(&project, &[]);
    assert!(without.contains("process has no terminal"), "{without}");
}

#[test]
fn no_agent_is_started_in_the_room_in_a_role_that_cannot_work() {
    let project = Project::new("room-role-fault");
    fs::create_dir_all(project.door.join(".agent-clockwork/roles")).unwrap();
    let fields = r#""plans": true, "flow": "cwk-flow-paint""#;
    let role = format!("---\n{{\"name\": \"architect\", {fields}}}\n---\n");
    project.write("door/.agent-clockwork/roles/architect.md", &role);
    let because = refusal(&project, &[]);
    assert!(because.contains("cwk-flow-paint"), "{because}");
    assert_eq!(project.read("started"), "");
}
