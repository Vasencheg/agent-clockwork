//! Which board, role and file a command takes.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use std::fs;

use project::{Project, isolated};

#[test]
fn a_new_board_is_made_here_also_by_an_agent_of_another_one() {
    let project = Project::new("options-init");
    let other = project.top.join("other");
    fs::create_dir(&other).unwrap();
    for line in ["init -q -b main", "commit -q --allow-empty -m one"] {
        let mut git = isolated("git", &project.top);
        git.args(line.split(' ')).current_dir(&other);
        assert!(git.status().unwrap().success());
    }
    let mut cwk = project.command(env!("CARGO_BIN_EXE_cwk"));
    cwk.arg("init")
        .current_dir(&other)
        .env("CWK_BOARD", project.door.join(".agent-clockwork"));
    let output = cwk.output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(other.join(".agent-clockwork").is_dir());
}

#[test]
fn a_log_that_is_no_text_can_be_attached() {
    let project = Project::new("options-log");
    fs::write(project.door.join("uart.log"), b"boot \xff\xfe ok\n").unwrap();
    let words = ["task", "attach", "--id", "peb-1", "--name", "uart.log"];
    let output = project.run(&[&words[..], &["--file", "uart.log"]].concat());
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn a_role_named_before_ipc_counts() {
    let project = Project::new("options-ipc");
    let output = project.run(&["--as", "reviewer", "ipc"]);
    let printed = String::from_utf8(output.stdout).unwrap();
    assert!(printed.starts_with("You are reviewer."), "{printed}");
}

#[test]
fn the_version_is_told_to_a_person_and_to_an_agent() {
    let project = Project::new("options-version");
    for words in [&["--version"][..], &["ipc", "--version"]] {
        let output = project.run(words);
        assert!(output.status.success(), "{output:?}");
        let printed = String::from_utf8(output.stdout).unwrap();
        let number = env!("CARGO_PKG_VERSION");
        assert!(printed.starts_with(&format!("cwk {number}")), "{printed}");
        assert_eq!(printed.lines().count(), 1);
    }
}

#[test]
fn an_agent_reads_the_same_prompt_as_a_person() {
    let project = Project::new("options-prompt");
    for words in
        [["task", "prompt", "--id", "peb-1"], ["role", "prompt", "--id", "reviewer"]]
    {
        let of_person = project.run(&[&words[..], &["--raw"]].concat());
        let of_agent = project.run(&[&["ipc"][..], &words].concat());
        assert!(of_agent.status.success(), "{of_agent:?}");
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
        let (person, agent) = (text(of_person.stdout), text(of_agent.stdout));
        assert_eq!(agent.trim_end(), person.trim_end());
        assert!(agent.contains("cwk-my-role"), "{agent}");
    }
}

#[test]
fn a_board_with_wrong_settings_ends_with_a_fault() {
    let project = Project::new("options-board");
    project.change("door/.agent-clockwork/settings.toml", "herdr-core", "nowhere");
    for words in [&["board"][..], &["ipc", "board"]] {
        let output = project.run(words);
        assert!(!output.status.success(), "{output:?}");
    }
}

#[test]
fn a_wrong_base_branch_is_not_shown_as_missing() {
    let project = Project::new("options-base");
    project.change(
        "door/.agent-clockwork/settings.toml",
        "base = \"main\"",
        "base = 5",
    );
    let output = project.run(&["settings", "show"]);
    let refusal = String::from_utf8(output.stderr).unwrap();
    assert!(refusal.contains("git.base"), "{refusal}");
}
