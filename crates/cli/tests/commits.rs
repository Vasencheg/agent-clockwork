//! What a checkpoint, a hand-over and a new name of a branch do in a git repository.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use std::path::PathBuf;
use std::process::{Command, Output};
use std::{env, fs, process};

use project::isolated;

const TASK: &str = r#"---
{
  "id": "peb-1",
  "title": "Door",
  "role": "dev",
  "kind": "task",
  "stage": "in-progress",
  "priority": "normal",
  "agent-started": true,
  "branch": "feat/door",
  "provides": [{"name": "fw", "type": "file"}]
}
---
"#;

/// A repository on the branch of its only task, which is removed at the end of its
/// test.
struct Project(PathBuf);

impl Project {
    fn new(name: &str) -> Project {
        let folder = env::temp_dir().join(format!("cwk-{name}-{}", process::id()));
        fs::create_dir_all(folder.join(".agent-clockwork/tasks")).unwrap();
        fs::create_dir_all(folder.join(".agent-clockwork/machine")).unwrap();
        let project = Project(folder.canonicalize().unwrap());
        project.git("init -q -b main");
        project.write(".git/info/exclude", ".agent-clockwork\n");
        project.write(".agent-clockwork/tasks/peb-1.md", TASK);
        let settings = "[git]\nbase = \"main\"\n[host]\nuse = \"process\"\n";
        project.write(".agent-clockwork/settings.toml", settings);
        project.write("a.c", "one\n");
        project.git("add a.c");
        project.git("commit -qm first");
        project.git("switch -qc feat/door");
        project
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).unwrap();
    }

    fn command(&self, program: &str) -> Command {
        let mut command = isolated(program, &self.0.join(".agent-clockwork/machine"));
        command
            .current_dir(&self.0)
            .env("CWK_MACHINE", self.0.join(".agent-clockwork/machine"));
        command
    }

    /// Run git, which may fail, and return what it prints.
    fn git(&self, line: &str) -> String {
        let output = self.command("git").args(line.split(' ')).output().unwrap();
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    fn output(&self, line: &[&str]) -> Output {
        let mut cwk = self.command(env!("CARGO_BIN_EXE_cwk"));
        cwk.args(["ipc", "task"]).args(line).args(["--id", "peb-1"]).output().unwrap()
    }

    /// Type a command that is carried out, and return what is printed.
    fn done(&self, line: &[&str]) -> String {
        let output = self.output(line);
        let refusal = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{line:?}: {refusal}");
        String::from_utf8(output.stdout).unwrap()
    }

    /// Type a command that is refused, and return why.
    fn refused(&self, line: &[&str]) -> String {
        let output = self.output(line);
        assert_eq!(output.status.code(), Some(1), "{line:?}");
        String::from_utf8(output.stderr).unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const SAVE: [&str; 3] = ["checkpoint", "--message", "second"];

#[test]
fn a_checkpoint_commits_what_git_tracks() {
    let project = Project::new("checkpoint");
    assert!(project.refused(&SAVE).contains("no changes in the tracked files."));
    project.write("a.c", "two\n");
    project.write("new.c", "x\n");
    let commit = |project: &Project| project.git("rev-parse --short HEAD");
    let printed = project.done(&SAVE);
    let line = format!("- commit {}: second", commit(&project));
    assert_eq!(printed.lines().last(), Some(&*line));
    assert_eq!(project.git("status --short"), "?? new.c");

    project.done(&["checkpoint", "--message", "third", "--files", "new.c"]);
    assert_eq!(project.git("status --short"), "");
    let task =
        fs::read_to_string(project.0.join(".agent-clockwork/tasks/peb-1.md")).unwrap();
    assert!(task.contains(&commit(&project)));
}

#[test]
fn a_conflict_is_resolved_before_it_is_committed() {
    let project = Project::new("conflict");
    project.write("a.c", "two\n");
    project.git("commit -qam two");
    project.git("switch -q main");
    project.write("a.c", "three\n");
    project.git("commit -qam three");
    project.git("switch -q feat/door");
    project.git("merge -q main");
    let refusal = project.refused(&SAVE);
    assert!(refusal.contains("a.c still has conflict marks."), "{refusal}");
    project.write("a.c", "both\n");
    project.done(&SAVE);
}

#[test]
fn nothing_is_committed_on_the_branch_of_others() {
    let project = Project::new("other-branch");
    project.git("switch -q main");
    project.write("a.c", "two\n");
    let refusal = project.refused(&SAVE);
    assert!(refusal.contains("peb-1 is work for branch feat/door, and"), "{refusal}");
    assert_eq!(project.git("log --format=%s"), "first");

    let deliver = ["--delivers", "fw=a.c", "--how", "hand", "--source", "ann"];
    let hand_off = [&["hand-off", "--report", "r"][..], &deliver].concat();
    let refusal = project.refused(&hand_off);
    assert!(refusal.contains("so its files cannot be checked."), "{refusal}");
}

#[test]
fn delivered_files_have_to_be_committed() {
    let project = Project::new("delivered");
    let deliver = |file: &str| {
        let value = format!("fw={file}");
        let line = ["hand-off", "--report", "r", "--how", "hand", "--source", "ann"];
        let line = [&line[..], &["--delivers", &value]].concat();
        project.output(&line)
    };
    let refusal = |output: Output| String::from_utf8(output.stderr).unwrap();
    project.write("new.c", "x\n");
    assert!(refusal(deliver("new.c")).contains("not committed: new.c."));
    // This new file is not delivered, so it may be the person's.
    project.write("a.c", "two\n");
    assert!(refusal(deliver("a.c")).contains("not committed: a.c."));
    project.done(&SAVE);
    assert!(deliver("a.c").status.success());
}

#[test]
fn a_branch_of_the_engine_is_renamed_with_the_task() {
    let project = Project::new("rename");
    let rename = ["branch", "--to", "feat/gate"];
    let refusal = project.refused(&rename);
    assert!(refusal.contains("feat/door was not made by the engine"), "{refusal}");
    project.git("config branch.feat/door.cwk-made true");
    let printed = project.done(&rename);
    assert_eq!(printed.lines().last(), Some("- branch: feat/door → feat/gate"));
    assert_eq!(project.git("branch --show-current"), "feat/gate");
}

#[test]
fn nothing_is_handed_over_where_git_cannot_say_what_is_committed() {
    let project = Project::new("broken-index");
    project.write("a.c", "two\n");
    let deliver = ["--delivers", "fw=a.c", "--how", "hand", "--source", "ann"];
    let hand_off = [&["hand-off", "--report", "r"][..], &deliver].concat();
    assert!(project.refused(&hand_off).contains("not committed: a.c"));
    project.write(".git/index", "broken");
    let refusal = project.refused(&hand_off);
    assert!(refusal.contains("peb-1 is not handed over"), "{refusal}");
}

#[test]
fn a_text_of_spaces_says_nothing() {
    let project = Project::new("blank");
    project.refused(&["halt", "--reason", "  "]);
    project.refused(&["hand-off", "--report", "  "]);
    let task =
        fs::read_to_string(project.0.join(".agent-clockwork/tasks/peb-1.md")).unwrap();
    assert!(task.contains("in-progress") && !task.contains("stopped"), "{task}");
}
