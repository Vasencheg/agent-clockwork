//! What agent programs are told that call the engine from their hooks.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Output, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

use project::isolated;
use serde_json::{Value, json};

/// A project with a board and one task in progress for an agent in that role, removed at the
/// end of its test.
struct Project(PathBuf, &'static str);

impl Project {
    fn new(name: &str, role: &'static str) -> Project {
        let folder = env::temp_dir().join(format!("cwk-hook-{name}-{}", process::id()));
        fs::create_dir_all(folder.join(".agent-clockwork/tasks")).unwrap();
        fs::create_dir_all(folder.join("machine")).unwrap();
        let project = Project(folder.canonicalize().unwrap(), role);
        project.write(".agent-clockwork/settings.toml", "[git]\nbase = \"main\"\n");
        let task = json!({
            "id": "peb-1", "title": "Door", "role": role, "kind": "task",
            "stage": "in-progress", "priority": "normal", "branch": "feat/a",
        });
        project
            .write(".agent-clockwork/tasks/peb-1.md", &format!("---\n{task}\n---\n"));
        project.git("init -q -b main");
        project.git("commit -q --allow-empty -m one");
        project.git("switch -q -c feat/a");
        project.git("commit -q --allow-empty -m two");
        project
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).unwrap();
    }

    fn task(&self) -> String {
        fs::read_to_string(self.0.join(".agent-clockwork/tasks/peb-1.md")).unwrap()
    }

    fn git(&self, line: &str) -> String {
        let mut git = isolated("git", &self.0);
        let output = git.args(line.split(' ')).current_dir(&self.0).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    /// Put another value under a key of the task.
    fn set(&self, key: &str, value: Value) {
        let task = self.task();
        let mut fields: Value =
            serde_json::from_str(task.split("---").nth(1).unwrap()).unwrap();
        fields[key] = value;
        self.write(".agent-clockwork/tasks/peb-1.md", &format!("---\n{fields}\n---\n"));
    }

    /// Call a hook as an agent program on the task does, and return what it prints.
    fn call(&self, line: &str, payload: &Value) -> String {
        self.send(line, &payload.to_string())
    }

    fn send(&self, line: &str, payload: &str) -> String {
        let output = self.output(line, payload);
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn output(&self, line: &str, payload: &str) -> Output {
        let mut cwk = isolated(env!("CARGO_BIN_EXE_cwk"), &self.0)
            .arg("hook")
            .args(line.split(' ').take(3))
            .current_dir(&self.0)
            .env("CWK_MACHINE", self.0.join("machine"))
            .env("CWK_TASK_ID", "peb-1")
            .env("CWK_ROLE", self.1)
            .env("CWK_RULES", "first")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        cwk.stdin.take().unwrap().write_all(payload.as_bytes()).unwrap();
        cwk.wait_with_output().unwrap()
    }

    /// Return what `claude` is told at the start of that conversation.
    fn started(&self, session: &str, source: &str) -> String {
        let payload = json!({"session_id": session, "source": source});
        self.call("started --agent claude", &payload)
    }

    /// Return why an integrator may not run a command, or an empty text.
    fn refusal(&self, line: &str) -> String {
        let payload = json!({"tool_input": {"command": line}});
        self.call("before-command --agent claude", &payload)
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_first_conversation_is_recorded_and_another_gets_the_whole_prompt() {
    let project = Project::new("started", "reviewer");
    assert_eq!(project.started("one", "startup"), "");
    let task = project.task();
    assert!(task.contains(r#""name": "one""#) && task.contains("first"), "{task}");
    assert_eq!(project.started("one", "resume"), "");

    let answer = project.started("two", "clear");
    assert!(answer.contains("additionalContext") && answer.contains("peb-1"));
    let task = project.task();
    assert!(task.contains(r#""name": "two""#) && !task.contains("first"), "{task}");
}

#[test]
fn a_shortened_conversation_gets_the_prompt_again_while_work_goes_on() {
    let project = Project::new("shortened", "reviewer");
    project.started("one", "startup");
    let answer = project.started("one", "compact");
    assert!(answer.contains("was shortened"), "{answer}");
    project.set("stage", json!("fixed"));
    assert_eq!(project.started("one", "compact"), "");
}

#[test]
fn a_prompt_too_long_for_a_hook_is_read_from_its_file() {
    let project = Project::new("long", "reviewer");
    project.started("one", "startup");
    let long = format!("{}{}", project.task(), "word ".repeat(3000));
    project.write(".agent-clockwork/tasks/peb-1.md", &long);
    let answer = project.started("two", "clear");
    assert!(answer.len() < 2000 && answer.contains("told/peb-1.md"), "{answer}");
    let prompt =
        fs::read_to_string(project.0.join(".agent-clockwork/told/peb-1.md")).unwrap();
    assert!(prompt.contains("word word"));
}

#[test]
fn a_subagent_gets_no_answer() {
    let project = Project::new("subagent", "reviewer");
    let call = |payload| project.call("started --agent agy", &payload);
    call(json!({"conversationId": "one"}));
    let subagent = json!({"conversationId": "two", "rootConversationId": "one"});
    assert_eq!(call(subagent), "");
    assert!(project.task().contains(r#""name": "one""#));
    let next = call(json!({"conversationId": "two", "rootConversationId": "two"}));
    assert!(next.contains("ephemeralMessage"), "{next}");
}

#[test]
fn a_role_uses_git_as_its_file_allows() {
    let project = Project::new("role", "integrator");
    assert!(project.refusal("git push").contains("may not run `git push`"));
    assert_eq!(project.refusal("git merge feat/b"), "");
    assert_eq!(project.refusal("make"), "");
}

#[test]
fn a_merge_into_the_main_branch_is_what_the_person_agreed_to() {
    let project = Project::new("merge", "integrator");
    let line = "git switch main && git merge feat/a";
    assert!(project.refusal(line).contains("before the person agrees"));

    let commit = project.git("rev-parse feat/a");
    let answered = |agreed| {
        json!({
            "text": "Merge?", "to": null, "answer": "yes", "agreed": agreed,
            "answered-by": {"person": "ann"},
            "merge": {"branch": "feat/a", "commit": commit, "into": "main"},
        })
    };
    project.set("question", answered(false));
    let refusal = project.refusal(line);
    assert!(refusal.contains("does not want"), "{refusal} {}", project.task());
    project.set("question", answered(true));
    assert_eq!(project.refusal(line), "");
    let other = project.refusal("git switch main && git merge feat/b");
    assert!(other.contains("and nothing else"), "{other}");

    project.git("commit -q --allow-empty -m three");
    assert!(project.refusal(line).contains("ask again"));
}

#[test]
fn an_agent_of_a_stopped_task_can_only_commit() {
    let project = Project::new("stopped", "integrator");
    project.set("halt", json!({"kind": "escalation", "reason": "No board."}));
    assert!(project.refusal("make").contains("No board."));
    assert!(project.refusal("git checkout a.c").contains("No board."));
    assert!(project.refusal("> a.c").contains("No board."));
    assert_eq!(project.refusal("git status | head; cwk ipc task checkpoint"), "");
}

#[test]
fn git_is_refused_where_the_board_cannot_be_read() {
    let project = Project::new("damaged", "integrator");
    project.write(".agent-clockwork/tasks/peb-1.md", "damaged");
    assert!(project.refusal("git merge x").contains("is not known"));
    // The hook fails for any other command, and prints no refusal: `claude` runs it.
    let payload = json!({"tool_input": {"command": "make"}}).to_string();
    let output = project.output("before-command --agent claude", &payload);
    assert!(!output.status.success() && output.stdout.is_empty(), "{output:?}");
}

#[test]
fn a_command_that_cannot_be_read_does_not_run() {
    let project = Project::new("unread", "integrator");
    for provider in ["claude", "agy", "opencode"] {
        for payload in ["", "damaged", "{}", r#"{"tool_input": {"line": "make"}}"#] {
            let line = format!("before-command --agent {provider}");
            let answer = project.send(&line, payload);
            assert!(
                answer.contains("could not be read"),
                "{provider} {payload}: {answer}"
            );
        }
    }
}

#[test]
fn half_an_emoji_in_a_call_does_not_let_a_command_through() {
    let project = Project::new("half", "reviewer");
    let refusal_of = |description: &str| {
        let command = r#"{"command": "git push", "description": "#;
        let payload = format!(r#"{{"tool_input": {command}"{description}"}}}}"#);
        project.send("before-command --agent claude", &payload)
    };
    for text in ["door", r"\ud83d", r"\ude00 door", r"\ud83d\ude00", r"\\ud83d \\"] {
        let answer = refusal_of(text);
        assert!(answer.contains("deny"), "{text}: {answer}");
    }
}

#[test]
fn opencode_is_told_the_same_in_plain_text() {
    let project = Project::new("opencode", "integrator");
    let started = |payload| project.call("started --agent opencode", &payload);
    assert_eq!(started(json!({"sessionID": "ses_one"})), "");
    assert!(project.task().contains(r#""name": "ses_one""#));
    let subagent = json!({"sessionID": "ses_two", "parentID": "ses_one"});
    assert_eq!(started(subagent), "");
    let shortened = started(json!({"sessionID": "ses_one", "isShortened": true}));
    assert!(shortened.contains("was shortened"), "{shortened}");
    let next = started(json!({"sessionID": "ses_two"}));
    assert!(next.contains("peb-1") && !next.starts_with('{'), "{next}");

    let refusal = |command: &str| {
        let payload = json!({"command": command, "workdir": project.0});
        project.call("before-command --agent opencode", &payload)
    };
    let push = refusal("git push");
    assert!(
        push.contains("may not run `git push`") && !push.starts_with('{'),
        "{push}"
    );
    let merge = refusal("git switch main && git merge feat/a");
    assert!(merge.contains("before the person agrees"), "{merge}");
    assert_eq!(refusal("make"), "");
}

#[test]
fn the_server_of_opencode_does_not_count_as_another_agent() {
    let project = Project::new("window", "reviewer");
    project.call("started --agent opencode", &json!({"sessionID": "ses_one"}));
    let script = r#"#!/bin/sh
case $1 in
serve) "$CWK" hook started --agent opencode;;
run) "$0" serve;;
*) "$0" $2;;
esac
exit
"#;
    let window = project.0.join("opencode");
    project.write("opencode", script);
    fs::set_permissions(&window, fs::Permissions::from_mode(0o755)).unwrap();
    project.write("payload", &json!({"sessionID": "ses_two"}).to_string());
    // It is left behind by the shell that starts it: an agent may run these tests, and
    // would stand above it.
    let line = r#"(./opencode "$@" < payload > printed; mv printed answer) &"#;
    let answer_to = |words: &str| {
        let started = isolated("sh", &project.0)
            .args(["-c", line, "sh"])
            .args(words.split(' '))
            .current_dir(&project.0)
            .env("CWK", env!("CARGO_BIN_EXE_cwk"))
            .env("CWK_MACHINE", project.0.join("machine"))
            .env("CWK_TASK_ID", "peb-1")
            .status()
            .unwrap();
        assert!(started.success());
        let answer = project.0.join("answer");
        let end = Instant::now() + Duration::from_secs(10);
        while !answer.exists() {
            assert!(Instant::now() < end, "the stand-in did not answer");
            thread::sleep(Duration::from_millis(10));
        }
        let text = fs::read_to_string(&answer).unwrap();
        fs::remove_file(answer).unwrap();
        text
    };
    // `run` is started by an agent here, and has a window above it.
    assert_eq!(answer_to("--auto run"), "");
    assert!(answer_to("run").contains("peb-1"));
}
