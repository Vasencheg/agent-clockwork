//! What the file of a role may name, and when a role that cannot work is found.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use std::fs;

use project::Project;

const BOARD: &str = "door/.agent-clockwork";

/// Put a role on the board. `fields` are more fields of its header.
fn add_role(project: &Project, name: &str, fields: &str) {
    fs::create_dir_all(project.top.join(BOARD).join("roles")).unwrap();
    let text = format!("---\n{{\"name\": \"{name}\", {fields}}}\n---\n\nDo it.\n");
    project.write(&format!("{BOARD}/roles/{name}.md"), &text);
}

fn add_document(project: &Project, name: &str, text: &str) {
    fs::create_dir_all(project.top.join(BOARD).join("documents")).unwrap();
    project.write(&format!("{BOARD}/documents/{name}.md"), text);
}

fn printed(project: &Project, words: &[&str]) -> String {
    let output = project.run(words);
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn refusal(project: &Project, words: &[&str]) -> String {
    let output = project.run(words);
    assert!(!output.status.success(), "{output:?}");
    String::from_utf8(output.stderr).unwrap()
}

/// Return a text without the breaks of its lines.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn a_role_that_names_what_the_engine_does_not_have_gets_no_task() {
    let project = Project::new("role-unknown");
    add_role(
        &project,
        "painter",
        r#""flow": "cwk-flow-implementer", "skills": ["cwk-paint"], "documents": ["cwk-colours"]"#,
    );
    let task = ["task", "new", "Paint", "--role", "painter", "--branch", "feat/paint"];
    let because = flat(&refusal(&project, &task));
    assert!(because.contains("`skills` names cwk-paint"), "{because}");
    assert!(because.contains("`documents` names cwk-colours"), "{because}");
}

#[test]
fn a_name_of_the_person_that_is_not_found_is_only_a_warning() {
    let project = Project::new("role-own-names");
    add_role(
        &project,
        "painter",
        r#""flow": "cwk-flow-implementer", "skills": ["mix-paint"], "documents": ["knowledge"]"#,
    );
    let checked = flat(&printed(&project, &["role", "check", "--id", "painter"]));
    assert!(checked.contains("names mix-paint, not found."), "{checked}");
    // It had that name before the documents of the engine got their prefix.
    assert!(checked.contains("The engine has cwk-knowledge."), "{checked}");
    printed(
        &project,
        &["task", "new", "Paint", "--role", "painter", "--branch", "feat/paint"],
    );
    let skill = "home-skill";
    let folder = project.top.join(".claude/skills").join(skill);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("SKILL.md"), "Mix it.").unwrap();
    let fields = format!(r#""flow": "cwk-flow-implementer", "skills": ["{skill}"]"#);
    add_role(&project, "painter", &fields);
    let checked = printed(&project, &["role", "check", "--id", "painter"]);
    assert!(checked.contains("all that its file names exists"), "{checked}");
}

#[test]
fn a_role_is_given_the_documents_of_its_board() {
    let project = Project::new("role-documents");
    add_document(&project, "door-wiring", "# How the Door Is Wired\n");
    add_role(
        &project,
        "painter",
        r#""flow": "cwk-flow-implementer", "documents": ["door-wiring", "cwk-task-model"]"#,
    );
    let prompt = printed(&project, &["role", "prompt", "--id", "painter", "--raw"]);
    let path = project.top.join(BOARD).join("documents/door-wiring.md");
    let path = path.canonicalize().unwrap();
    assert!(prompt.contains("How the Door Is Wired"), "{prompt}");
    assert!(prompt.contains(&path.display().to_string()), "{prompt}");
    assert!(prompt.contains("The Task Model"), "{prompt}");
}

#[test]
fn a_document_has_the_name_of_its_entry_in_the_folder() {
    let project = Project::new("role-document-link");
    let documents = project.top.join(BOARD).join("documents");
    fs::create_dir_all(&documents).unwrap();
    project.write("door/wiring.md", "# How the Door Is Wired\n");
    std::os::unix::fs::symlink("../../wiring.md", documents.join("door-wiring.md"))
        .unwrap();
    // What an editor leaves behind is no document.
    project.write(&format!("{BOARD}/documents/.door.md"), "half");
    let fields = r#""flow": "cwk-flow-implementer", "documents": ["door-wiring"]"#;
    add_role(&project, "painter", fields);
    let prompt = printed(&project, &["role", "prompt", "--id", "painter", "--raw"]);
    assert!(prompt.contains("How the Door Is Wired"), "{prompt}");
}

#[test]
fn a_role_with_a_prompt_that_does_not_exist_cannot_work() {
    let project = Project::new("role-prompt");
    let fields = r#""flow": "cwk-flow-implementer", "prompt": "painting""#;
    add_role(&project, "painter", fields);
    let because = flat(&refusal(&project, &["role", "check", "--id", "painter"]));
    assert!(because.contains("`prompt` names painting"), "{because}");
    fs::create_dir_all(project.top.join(BOARD).join("prompts")).unwrap();
    project.write(&format!("{BOARD}/prompts/painting.md"), "Paint.\n");
    printed(&project, &["role", "check", "--id", "painter"]);
}

#[test]
fn a_document_of_a_board_has_no_name_of_the_engine() {
    let project = Project::new("role-document-names");
    add_document(&project, "cwk-task-model", "# Mine\n");
    let because = refusal(&project, &["role", "list"]);
    assert!(because.contains("the document cwk-task-model"), "{because}");
    // The agents that are at work read that of the engine all the same.
    let prompt = printed(&project, &["role", "prompt", "--id", "reviewer", "--raw"]);
    assert!(prompt.contains("The Task Model"), "{prompt}");
    // One that the engine does not have is given to nobody.
    add_document(&project, "cwk-colours", "# Our Colours\n");
    let fields = r#""flow": "cwk-flow-implementer", "documents": ["cwk-colours"]"#;
    add_role(&project, "painter", fields);
    let prompt = printed(&project, &["role", "prompt", "--id", "painter", "--raw"]);
    assert!(!prompt.contains("Our Colours"), "{prompt}");
}

#[test]
fn a_motor_does_not_start_while_a_role_with_work_cannot_work() {
    let project = Project::new("role-motor");
    let good = r#""flow": "cwk-flow-implementer""#;
    let broken = r#""flow": "cwk-flow-painter""#;
    for role in ["painter", "plumber", "gardener"] {
        add_role(&project, role, good);
    }
    for role in ["painter", "plumber"] {
        let branch = format!("feat/{role}");
        printed(
            &project,
            &["task", "new", "Do it", "--role", role, "--branch", &branch],
        );
    }
    for role in ["painter", "plumber", "gardener"] {
        add_role(&project, role, broken);
    }
    for words in [&["motor", "start"][..], &["motor", "once"]] {
        let because = flat(&refusal(&project, words));
        assert!(because.contains("the motor was not started"), "{because}");
        assert!(because.contains("role painter"), "{because}");
        assert!(because.contains("role plumber"), "{because}");
        // No task needs it, so it stands in no one's way.
        assert!(!because.contains("gardener"), "{because}");
    }
    let listed = flat(&printed(&project, &["role", "list"]));
    assert!(listed.contains("the file of the role gardener is wrong"), "{listed}");
}

#[test]
fn a_motor_does_not_start_without_a_role_that_it_needs() {
    let project = Project::new("role-gone");
    let fields = r#""flow": "cwk-flow-implementer""#;
    add_role(&project, "painter", fields);
    let task = ["task", "new", "Paint", "--role", "painter", "--branch", "feat/paint"];
    printed(&project, &task);
    fs::remove_file(project.top.join(BOARD).join("roles/painter.md")).unwrap();
    let room = r#"{"id": "room-abc123", "role": "decorator", "conversation": null}"#;
    project.write(&format!("{BOARD}/room.json"), room);
    for words in [&["motor", "start"][..], &["motor", "once"]] {
        let because = flat(&refusal(&project, words));
        assert!(because.contains("no role painter on this board"), "{because}");
        assert!(because.contains("no role decorator on this board"), "{because}");
        assert!(because.contains("needed for the room"), "{because}");
    }
}

const PLANNER: [&str; 4] = ["ipc", "--as", "architect", "knowledge"];

#[test]
fn a_planner_writes_a_note_that_the_other_role_finds() {
    let project = Project::new("role-note-for-other");
    let write = ["write", "--id", "adc", "--role", "developer", "Use 16 samples."];
    printed(&project, &[&PLANNER[..], &write[..]].concat());
    let own = ["ipc", "--as", "developer", "knowledge", "show", "--id", "adc"];
    assert!(printed(&project, &own).contains("Use 16 samples."));
    // It has to read the note before it can extend it.
    let show = ["show", "--id", "adc", "--role", "developer"];
    let shown = printed(&project, &[&PLANNER[..], &show[..]].concat());
    assert!(shown.contains("Use 16 samples."), "{shown}");
    let list = printed(&project, &[&PLANNER[..], &["list"][..]].concat());
    assert!(!list.contains("adc"), "it is not a note of the planner: {list}");
    let journal = project.top.join(BOARD).join("journal.jsonl");
    let journal = fs::read_to_string(journal).unwrap();
    assert!(journal.contains("architect, an agent"), "{journal}");
}

#[test]
fn a_role_that_does_not_plan_reaches_only_its_own_notes() {
    let project = Project::new("role-note-refused");
    printed(&project, &["knowledge", "write", "--id", "a", "--role", "reviewer", "x"]);
    for command in [
        &["list", "--role", "reviewer"][..],
        &["show", "--id", "a", "--role", "reviewer"],
        &["write", "--id", "a", "--role", "reviewer", "y"],
    ] {
        let agent = ["ipc", "--as", "developer", "knowledge"];
        let because = flat(&refusal(&project, &[&agent[..], command].concat()));
        assert!(because.contains("developer does not plan"), "{because}");
    }
    let own = ["knowledge", "write", "--id", "a", "--role", "developer", "y"];
    printed(&project, &[&["ipc", "--as", "developer"][..], &own[..]].concat());
}

#[test]
fn a_note_for_a_role_that_does_not_exist_is_refused() {
    let project = Project::new("role-note-nobody");
    let write = ["knowledge", "write", "--id", "a", "--role", "develper", "x"];
    let because = flat(&refusal(&project, &write));
    assert!(because.contains("there is no role develper"), "{because}");
}

#[test]
fn a_file_that_names_no_topic_is_listed_with_what_to_do() {
    let project = Project::new("role-note-misnamed");
    let folder = format!("{BOARD}/knowledge/developer");
    fs::create_dir_all(project.top.join(&folder)).unwrap();
    project.write(&format!("{folder}/ADC-Noise.md"), "Use 16 samples.\n");
    let own = ["--as", "developer", "knowledge", "list"];
    let list = flat(&printed(&project, &own));
    assert!(list.contains("ADC-Noise: not a valid topic name"), "{list}");
}
