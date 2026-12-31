//! Which messages reach an agent after a command. `hc` is a small script here.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::{env, fs, process};

use project::isolated;

/// Answers that an agent waits for input, and writes down what it is told. While a file
/// `silent` is there, it does not say how an agent does.
const HC: &str = r#"#!/bin/sh
if [ "$1" = get ] && [ -f "$BOARD/../silent" ]; then
    echo '{"error": {"kind": "locked", "message": "the server is locked"}}'
    exit 1
elif [ "$1" = get ]; then
    printf '{"labels": {"board": "%s"}, "state": "live", ' "$BOARD"
    echo '"turn": 2, "created_ms": 1, "status": {"state": "idle"}}'
else
    echo "$@" >> "$BOARD/../said"
    echo '{}'
fi
"#;

const SETTINGS: &str = "[git]\nbase = \"main\"\n[host]\nuse = \"herdr-core\"\n";

/// A goal in progress that asks the person.
const GOAL: &str = r#"---
{
  "id": "peb-1",
  "title": "Door",
  "role": "architect",
  "kind": "task",
  "stage": "in-progress",
  "priority": "normal",
  "branch": "feat/door",
  "question": {"text": "Which?", "to": null}
}
---
"#;

/// A project with a board, which is removed at the end of its test.
struct Project(PathBuf);

impl Project {
    fn new(name: &str) -> Project {
        let folder = env::temp_dir().join(format!("cwk-{name}-{}", process::id()));
        fs::create_dir_all(folder.join(".agent-clockwork/tasks")).unwrap();
        fs::create_dir_all(folder.join("bin")).unwrap();
        fs::create_dir_all(folder.join("machine")).unwrap();
        let project = Project(folder.canonicalize().unwrap());
        let part = GOAL.replace("peb-1", "peb-2").replace("in-progress", "new");
        let part = part.replace(r#""branch""#, r#""parent": "peb-1", "branch""#);
        project.write(".agent-clockwork/tasks/peb-1.md", GOAL);
        project.write(".agent-clockwork/tasks/peb-2.md", &part);
        project.write(".agent-clockwork/settings.toml", SETTINGS);
        project.write("bin/hc", HC);
        let hc = project.0.join("bin/hc");
        fs::set_permissions(hc, fs::Permissions::from_mode(0o755)).unwrap();
        let mut git = isolated("git", &project.0);
        let made = git.args(["init", "-q", "-b", "main"]).current_dir(&project.0);
        assert!(made.status().unwrap().success());
        project
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).unwrap();
    }

    /// Type a command in the terminal of that task, or in one of the person if it is
    /// empty. Return what is printed.
    fn type_at(&self, terminal: &str, line: &[&str]) -> String {
        let path = env::var("PATH").unwrap();
        let output = isolated(env!("CARGO_BIN_EXE_cwk"), &self.0)
            .args(line)
            .current_dir(&self.0)
            .env("PATH", format!("{}:{path}", self.0.join("bin").display()))
            .env("CWK_MACHINE", self.0.join("machine"))
            .env("BOARD", self.0.join(".agent-clockwork"))
            .env("CWK_TASK_ID", terminal)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    /// Return what `hc` was told to do.
    fn said(&self) -> String {
        fs::read_to_string(self.0.join("said")).unwrap_or_default()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        // What cannot be removed is left to the system, which clears its own folder.
        let _ = fs::remove_dir_all(&self.0);
    }
}

const ANSWER: [&str; 6] = ["task", "answer", "--id", "peb-1", "--text", "Blue."];

#[test]
fn an_answer_reaches_the_agent_that_waits() {
    let project = Project::new("answer");
    let printed = project.type_at("", &ANSWER);
    assert!(printed.contains("agent carried on"), "{printed}");
    let messages = project.said();
    assert!(
        messages.starts_with("send --json peb-1 -- `peb-1` is yours to go on with.")
    );
    assert!(messages.contains("\n\nBlue.\n"), "{messages}");
}

#[test]
fn it_is_said_why_the_state_of_an_agent_is_not_known() {
    let project = Project::new("silent");
    project.write("silent", "");
    let printed = project.type_at("", &ANSWER);
    let words: Vec<&str> = printed.split_whitespace().collect();
    assert!(words.join(" ").contains("the server is locked"), "{printed}");
    assert_eq!(project.said(), "");
}

#[test]
fn an_agent_is_not_told_what_it_did_itself() {
    let project = Project::new("own");
    project.type_at("peb-1", &ANSWER);
    assert_eq!(project.said(), "");
}

#[test]
fn the_terminal_of_abandoned_work_is_closed() {
    let project = Project::new("abandon");
    project.type_at("", &["task", "abandon", "--id", "peb-2", "--reason", "No need"]);
    assert_eq!(project.said(), "kill --json peb-2\n");
}
