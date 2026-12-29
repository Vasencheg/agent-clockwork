//! The board on a branch of its own: what is kept there, and where it may be sent.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use std::path::PathBuf;
use std::process::{Command, Output};
use std::{env, fs, process};

use project::isolated;

/// A role that the person wrote.
const ROLE: &str = include_str!("../../../assets/roles/reviewer.md");

/// A project with a board, beside two empty repositories to send to.
struct Project {
    top: PathBuf,
    door: PathBuf,
}

impl Project {
    fn new(name: &str) -> Project {
        let top = env::temp_dir().join(format!("cwk-kept-{name}-{}", process::id()));
        fs::create_dir_all(top.join("machine")).unwrap();
        let top = top.canonicalize().unwrap();
        let project = Project { door: top.join("door"), top };
        fs::create_dir_all(&project.door).unwrap();
        for repository in ["code.git", "board.git"] {
            let path = project.top.join(repository).display().to_string();
            project.git(&["init", "-q", "--bare", &path]);
        }
        project.git(&["init", "-q", "-b", "main"]);
        project.write("a.c", "one\n");
        project.git(&["add", "a.c"]);
        project.git(&["commit", "-qm", "first"]);
        project.git(&["remote", "add", "origin", "../code.git"]);
        let settings = "[host]\nuse = \"process\"\n[notify]\ncommand = []\n";
        fs::write(project.top.join("machine/settings.toml"), settings).unwrap();
        project
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.door.join(name), text).unwrap();
    }

    fn command(&self, program: &str, words: &[&str]) -> Output {
        let mut command = isolated(program, &self.top);
        command
            .args(words)
            .current_dir(&self.door)
            .env("CWK_MACHINE", self.top.join("machine"));
        command.output().unwrap()
    }

    fn git(&self, words: &[&str]) -> String {
        let output = self.command("git", words);
        assert!(output.status.success(), "{words:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    fn cwk(&self, words: &[&str]) -> String {
        let output = self.command(env!("CARGO_BIN_EXE_cwk"), words);
        assert!(output.status.success(), "{words:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn refusal(&self, program: &str, words: &[&str]) -> String {
        let output = self.command(program, words);
        assert!(!output.status.success(), "{words:?}: {output:?}");
        String::from_utf8(output.stderr).unwrap()
    }

    fn board_files(&self) -> Vec<String> {
        let names = self.git(&["ls-tree", "-r", "--name-only", "agent-clockwork"]);
        names.lines().map(ToString::to_string).collect()
    }

    fn new_task(&self) {
        let task = ["task", "new", "Door", "--role", "reviewer", "--branch", "feat/a"];
        self.cwk(&task);
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.top);
    }
}

#[test]
fn a_deleted_board_comes_back() {
    let project = Project::new("back");
    project.cwk(&["init"]);
    // It is copied with the next change of the board.
    project.write(".agent-clockwork/roles/tools.md", ROLE);
    project.new_task();
    let files = project.board_files();
    assert!(files.contains(&"roles/tools.md".to_string()), "{files:?}");
    assert!(files.iter().any(|name| name.starts_with("tasks/")), "{files:?}");
    assert!(!files.contains(&"settings.toml".to_string()), "{files:?}");

    let before = project.cwk(&["ipc", "board"]);
    fs::remove_dir_all(project.door.join(".agent-clockwork")).unwrap();
    project.cwk(&["init"]);
    let role = fs::read_to_string(project.door.join(".agent-clockwork/roles/tools.md"))
        .unwrap();
    assert_eq!(role, ROLE);
    assert_eq!(project.cwk(&["ipc", "board"]), before);
    assert_eq!(project.git(&["-C", ".agent-clockwork", "status", "--short"]), "");
}

#[test]
fn the_branch_of_the_board_has_nothing_of_the_code() {
    let project = Project::new("apart");
    project.cwk(&["init"]);
    project.new_task();
    let common = project.command("git", &["merge-base", "main", "agent-clockwork"]);
    assert_eq!(common.status.code(), Some(1), "{common:?}");
    assert!(!project.board_files().contains(&"a.c".to_string()));
    assert_eq!(project.git(&["log", "--format=%s", "main"]), "first");
    assert_eq!(project.git(&["status", "--short"]), "");
    let subject = project.git(&["log", "-1", "--format=%an: %s", "agent-clockwork"]);
    assert!(subject.ends_with(": planned"), "{subject}");
}

#[test]
fn a_board_that_was_there_before_is_put_in_git() {
    let project = Project::new("before");
    fs::create_dir_all(project.door.join(".agent-clockwork/roles")).unwrap();
    project.write(".agent-clockwork/roles/tools.md", ROLE);
    project.write(".agent-clockwork/settings.toml", "[git]\nbase = \"main\"\n");
    let shown = project.cwk(&["board"]);
    assert!(shown.contains("the board is not in git"), "{shown}");
    project.cwk(&["init"]);
    assert!(project.board_files().contains(&"roles/tools.md".to_string()));
    let shown = project.cwk(&["board"]);
    assert!(!shown.contains("not in git"), "{shown}");
}

#[test]
fn the_board_is_sent_only_to_its_own_repository() {
    let project = Project::new("sent");
    project.cwk(&["init"]);
    let refusal = project.refusal("git", &["push", "--all", "origin"]);
    assert!(refusal.contains("agent-clockwork is the board"), "{refusal}");
    project.git(&["push", "-q", "origin", "main"]);

    let shown = project.cwk(&["init", "--remote", "../board.git"]);
    assert!(shown.contains("nothing is sent by itself"), "{shown}");
    project.new_task();
    let sent = |repository: &str| {
        project.git(&["-C", repository, "for-each-ref", "--format=%(refname:short)"])
    };
    assert_eq!(sent("../board.git"), "");
    project.git(&["-C", ".agent-clockwork", "push", "-q"]);
    assert_eq!(sent("../board.git"), "agent-clockwork");
    project.refusal("git", &["push", "--all", "origin"]);
    project.refusal("git", &["push", "--mirror", "origin"]);
    assert_eq!(sent("../code.git"), "main");
}

#[test]
fn a_repository_that_is_not_there_is_refused() {
    let project = Project::new("no-remote");
    project.write("notes.txt", "Not a repository.");
    for address in ["../gone.git", "file:///gone.git", "./a:b", "notes.txt", "", ":"] {
        let refusal =
            project.refusal(env!("CARGO_BIN_EXE_cwk"), &["init", "--remote", address]);
        assert!(refusal.contains("no git repository at"), "{address}: {refusal}");
        assert!(!project.door.join(".agent-clockwork").exists(), "{address}");
    }
    project.cwk(&["init", "--remote", "host.example:board.git"]);
}

#[test]
fn a_hook_of_the_project_stays() {
    let project = Project::new("hook");
    project.write(".git/hooks/pre-push", "#!/bin/sh\nexit 0\n");
    let output = project.command(env!("CARGO_BIN_EXE_cwk"), &["init"]);
    let shown = String::from_utf8(output.stdout).unwrap();
    assert!(shown.contains("a pre-push hook of its own"), "{shown}");
    let hook = fs::read_to_string(project.door.join(".git/hooks/pre-push")).unwrap();
    assert_eq!(hook, "#!/bin/sh\nexit 0\n");
}

#[test]
fn a_hook_of_the_project_does_not_stop_the_board() {
    let project = Project::new("strict");
    project.cwk(&["init"]);
    for name in ["pre-commit", "commit-msg", "post-checkout"] {
        let hook = project.door.join(".git/hooks").join(name);
        fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
        let status = Command::new("chmod").arg("+x").arg(&hook).status().unwrap();
        assert!(status.success());
    }
    project.new_task();
    assert_eq!(project.git(&["-C", ".agent-clockwork", "status", "--short"]), "");
}

#[test]
fn a_copy_of_the_project_does_not_write_on_the_first_board() {
    let project = Project::new("copy");
    project.cwk(&["init"]);
    let first = project.git(&["rev-parse", "agent-clockwork"]);
    let copy = Project { top: project.top.join("x"), door: project.top.join("copy") };
    let copied =
        Command::new("cp").arg("-r").args([&project.door, &copy.door]).status();
    assert!(copied.unwrap().success());
    let machine = project.top.join("machine");
    fs::create_dir_all(&copy.top).unwrap();
    std::os::unix::fs::symlink(machine, copy.top.join("machine")).unwrap();

    copy.new_task();
    let shown = copy.command(env!("CARGO_BIN_EXE_cwk"), &["board"]);
    let shown = String::from_utf8([shown.stdout, shown.stderr].concat()).unwrap();
    assert!(shown.contains("moved or copied"), "{shown}");
    assert_eq!(project.git(&["rev-parse", "agent-clockwork"]), first);

    copy.cwk(&["init"]);
    let shown = copy.cwk(&["board"]);
    assert!(!shown.contains("moved or copied"), "{shown}");
    assert_ne!(copy.git(&["rev-parse", "agent-clockwork"]), first);
    assert_eq!(project.git(&["rev-parse", "agent-clockwork"]), first);
    project.new_task();
    assert_eq!(project.git(&["-C", ".agent-clockwork", "status", "--short"]), "");
}

#[test]
fn a_branch_with_code_is_not_taken_for_the_board() {
    let project = Project::new("taken");
    project.git(&["branch", "agent-clockwork"]);
    let refusal = project.refusal(env!("CARGO_BIN_EXE_cwk"), &["init"]);
    assert!(
        refusal.contains("agent-clockwork is a branch with your code"),
        "{refusal}"
    );
}
