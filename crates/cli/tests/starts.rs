//! What a start of a task does: the agent program, its folder, and what is written
//! down.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Stdio;
use std::thread;
use std::time::Duration;

use project::Project;
use serde_json::{Value, json};

const FIRST: &str = "door/.agent-clockwork/tasks/peb-1.md";

/// Git that fails when it is asked for its working trees.
const GIT_WITHOUT_LIST: &str = r#"#!/bin/sh
[ "$1 $2" = "worktree list" ] && { echo "the list is broken" >&2; exit 128; }
PATH=${PATH#*:}
exec git "$@"
"#;

/// Git that has a fault of its own where it is asked about a branch.
const GIT_WITHOUT_BRANCHES: &str = r#"#!/bin/sh
case "$1 $2" in
"rev-parse --verify"|"merge-base --is-ancestor") echo "the disk is broken" >&2; exit 128;;
esac
PATH=${PATH#*:}
exec git "$@"
"#;

/// Git that cannot say whether a commit is in a branch.
const GIT_WITHOUT_ANCESTORS: &str = r#"#!/bin/sh
[ "$1 $2" = "merge-base --is-ancestor" ] && { echo "the disk is broken" >&2; exit 128; }
PATH=${PATH#*:}
exec git "$@"
"#;

#[test]
fn work_that_git_cannot_find_does_not_count_as_merged() {
    let project = Project::new("git-ancestors");
    project.git(&["branch", "feat/one"]);
    let head = fs::read_to_string(project.door.join(".git/refs/heads/main")).unwrap();
    let head = head.trim();
    let made = format!(
        r#"
  "steps": [{{"said": "x", "commit": "{head}"}}],
  "provides": [{{"name": "code", "type": "file",
    "delivered": {{"value": "a.c", "by": "code", "source": "x", "commit": "{head}"}}}}],"#
    );
    project.add_task("peb-3", "feat/one", &made);
    project.change(
        "door/.agent-clockwork/tasks/peb-3.md",
        r#""stage": "new""#,
        r#""stage": "fixed""#,
    );
    let needs = r#"
  "requires": [{"task": "peb-3", "name": "code"}],"#;
    project.add_task("peb-4", "feat/four", needs);
    project.write("bin/git", GIT_WITHOUT_ANCESTORS);
    let program = project.top.join("bin/git");
    fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
    let refusal = project.refusal("peb-4");
    assert!(refusal.contains("the disk is broken"), "{refusal}");
}

#[test]
fn a_fault_of_git_does_not_count_as_a_merged_branch() {
    let project = Project::new("git-fault");
    project.write("bin/git", GIT_WITHOUT_BRANCHES);
    let program = project.top.join("bin/git");
    fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
    let refusal = project.refusal("peb-1");
    assert!(refusal.contains("the disk is broken"), "{refusal}");
    assert_eq!(project.read("started"), "");
}

#[test]
fn no_agent_is_started_if_its_commands_would_not_be_checked() {
    for (provider, file) in
        [("claude", ".claude/settings.local.json"), ("agy", ".agents/hooks.json")]
    {
        let project = Project::new(&format!("hooks-{provider}"));
        let settings = project.read("door/.agent-clockwork/settings.toml");
        let settings = format!("{settings}[default]\nagent = \"{provider}\"\n");
        project.write("door/.agent-clockwork/settings.toml", &settings);
        project.is_started("peb-1");
        project.change(FIRST, "in-progress", "new");
        fs::remove_file(project.top.join("started")).unwrap();

        let hooks = format!("door/.agent-clockwork/trees/door_cwk/{file}");
        project.write(&hooks, "damaged");
        let refusal = project.refusal("peb-1");
        assert!(refusal.contains("hooks could not be written"), "{refusal}");
        assert_eq!(project.read("started"), "");
        assert_eq!(project.read(&hooks), "damaged");
    }
}

#[test]
fn a_started_task_has_an_agent_in_the_folder_of_agents() {
    let project = Project::new("first");
    project.is_started("peb-1");

    let task = project.read(FIRST);
    assert!(task.contains(r#""stage": "in-progress""#), "{task}");
    assert!(task.contains(r#""agent-started": true"#), "{task}");
    let session = project.started_with("--session-id").unwrap();
    assert!(task.contains(&session), "{task}");
    assert_eq!(session.len(), 36);
    assert_eq!(session.as_bytes()[14], b'4');

    let folder = project.top.join("door/.agent-clockwork/trees/door_cwk");
    let branch = fs::read_to_string(project.door.join(".git/worktrees/door_cwk/HEAD"));
    assert_eq!(branch.unwrap().trim(), "ref: refs/heads/feat/one");
    assert!(project.read("started").contains(&folder.display().to_string()));
    assert_eq!(project.git(&["branch", "--show-current"]).trim(), "main");
    assert!(folder.join(".claude/settings.local.json").is_file());
    assert!(
        project.read("door/.agent-clockwork/journal.jsonl").contains("agent started")
    );
    assert!(!project.read("door/.agent-clockwork/told/peb-1.md").is_empty());
}

#[test]
fn an_agent_that_did_not_start_leaves_the_task_as_it_was() {
    let project = Project::new("failed");
    project.write("machine/settings.toml", "[resources.jet]\ncapacity = 1\n");
    let before = project.read(FIRST);
    project.write("full", "");
    let refusal = project.refusal("peb-1");
    assert!(refusal.contains("full"), "{refusal}");
    assert_eq!(project.read(FIRST), before);
    assert!(!project.read("machine/in-use/in-use.json").contains("peb-1"));

    fs::remove_file(project.top.join("full")).unwrap();
    project.is_started("peb-1");
    assert!(project.read("machine/in-use/in-use.json").contains("peb-1"));
}

#[test]
fn a_start_that_is_refused_takes_nothing_on_the_machine() {
    let project = Project::new("refused");
    let settings = "[machine]\nslots = 1\n[roles.reviewer]\nagent = \"nosuchagent\"\n";
    project.write("machine/settings.toml", settings);
    let refusal = project.refusal("peb-1");
    assert!(refusal.contains("nosuchagent"), "{refusal}");
    assert!(!project.read("machine/in-use/in-use.json").contains("peb-1"));
}

#[test]
fn an_agent_goes_on_in_its_conversation() {
    let project = Project::new("resumed");
    project.is_started("peb-1");
    let session = project.started_with("--session-id");
    let whole = project.read("started").len();
    project.change(FIRST, "in-progress", "new");
    project.is_started("peb-1");
    assert_eq!(project.started_with("--resume"), session);
    // It knows its rules, and reads only what is new.
    assert!(project.read("started").len() < whole / 2);

    // With other rules it reads all of them again.
    let task = project.read(FIRST);
    let rules = task.split(r#""rules": ""#).nth(1).unwrap().split('"').next().unwrap();
    project.change(FIRST, rules, "older");
    project.change(FIRST, "in-progress", "new");
    project.is_started("peb-1");
    assert_eq!(project.started_with("--resume"), session);
    assert!(project.read("started").len() > whole);
}

#[test]
fn an_agent_that_waits_is_told_and_no_second_one_is_started() {
    let project = Project::new("told");
    project.is_started("peb-1");
    project.change(FIRST, "in-progress", "new");
    fs::remove_file(project.top.join("started")).unwrap();
    project.set_terminal("peb-1", "working");
    let refusal = project.refusal("peb-1");
    assert!(refusal.contains("in the middle of a turn"), "{refusal}");
    project.set_terminal("peb-1", "idle");
    project.is_started("peb-1");
    assert!(project.read("said").contains("send"));
    assert_eq!(project.read("started"), "");
}

#[test]
fn a_task_that_changed_meanwhile_is_decided_again() {
    let project = Project::new("again");
    let task = project.top.join(FIRST);
    project.write("meanwhile", &format!("echo A note. >> {}", task.display()));
    project.is_started("peb-1");
    let saved = project.read(FIRST);
    assert!(saved.contains("in-progress") && saved.contains("A note."), "{saved}");
    assert_eq!(project.read("said"), "");
}

#[test]
fn an_agent_is_ended_if_its_task_may_not_start_any_more() {
    let project = Project::new("ended");
    let task = project.top.join(FIRST);
    let close = format!("sed -i s/new/closed/ {}", task.display());
    project.set_terminal("peb-1", "working");
    fs::rename(project.top.join("terminal-peb-1"), project.top.join("later")).unwrap();
    project.write("meanwhile", &format!("{close}; mv $TOP/later $TOP/terminal-peb-1"));
    let refusal = project.refusal("peb-1");
    assert!(refusal.contains("Its agent was ended."), "{refusal}");
    assert_eq!(project.read("said"), "killed\n");
}

#[test]
fn changes_are_not_taken_to_another_branch_and_new_files_are() {
    let project = Project::new("switch");
    project.is_started("peb-1");
    project.change(FIRST, "in-progress", "fixed");
    project.write("door/.agent-clockwork/trees/door_cwk/a.c", "two\n");
    let refusal = project.refusal("peb-2");
    assert!(refusal.contains("not committed: a.c"), "{refusal}");
    project.write("door/.agent-clockwork/trees/door_cwk/a.c", "one\n");
    project.write("door/.agent-clockwork/trees/door_cwk/new.c", "two\n");
    let output = project.start("peb-2");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success() && text.contains("new.c"), "{text}");
}

#[test]
fn the_folder_of_the_person_is_never_used() {
    let project = Project::new("person");
    project.git(&["switch", "-q", "-c", "feat/one"]);
    let refusal = project.refusal("peb-1");
    assert!(refusal.contains("project folder, which is yours"), "{refusal}");
}

#[test]
fn each_branch_can_have_a_folder_and_there_is_a_limit() {
    let project = Project::new("folders");
    let own = "[isolation]\nuse = \"worktree\"\n[worktree]\nmax_folders = 1\n[git]";
    project.change("door/.agent-clockwork/settings.toml", "[git]", own);
    project.is_started("peb-1");
    assert!(project.door.join(".agent-clockwork/trees/feat-one/a.c").is_file());
    project.set_terminal("peb-1", "idle");
    let refusal = project.refusal("peb-2");
    assert!(refusal.contains("no folder is free"), "{refusal}");

    // A folder outside of the project says whose it is.
    let outside = "max_folders = 2\nplace = \"../out\"";
    project.change("door/.agent-clockwork/settings.toml", "max_folders = 1", outside);
    fs::remove_file(project.top.join("terminal-peb-1")).unwrap();
    project.is_started("peb-2");
    assert!(project.top.join("out/door_cwk-feat-two/a.c").is_file());
}

#[test]
fn a_folder_that_git_would_take_for_new_files_is_not_made() {
    let project = Project::new("ignored");
    let place = "[worktree]\nplace = \"trees\"\n[git]";
    project.change("door/.agent-clockwork/settings.toml", "[git]", place);
    let refusal = project.refusal("peb-1");
    assert!(refusal.contains("git does not ignore"), "{refusal}");
    assert!(!project.door.join("trees").exists());
}

#[test]
fn a_fault_after_the_start_does_not_free_what_the_agent_holds() {
    let project = Project::new("held");
    project.write("machine/settings.toml", "[resources.jet]\ncapacity = 1\n");
    // The journal cannot be written any more once the agent runs.
    let journal =
        project.door.join(".agent-clockwork/journal.jsonl").display().to_string();
    project.write("meanwhile", &format!("rm -f {journal}; mkdir {journal}"));
    let refusal = project.refusal("peb-1");
    assert!(refusal.contains("journal"), "{refusal}");
    assert!(project.read(FIRST).contains("in-progress"));
    assert!(project.read("machine/in-use/in-use.json").contains("peb-1"));
}

#[test]
fn an_agent_is_told_what_the_task_asks_for_when_it_starts() {
    let project = Project::new("edited");
    let lock = File::open(&project.door).unwrap();
    lock.lock().unwrap();
    let mut start = project.command(env!("CARGO_BIN_EXE_cwk"));
    let mut start = start
        .args(["task", "start", "--id", "peb-1"])
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    // The start waits for the project now, and the task is edited before it goes on.
    thread::sleep(Duration::from_millis(500));
    let text = project.read(FIRST);
    project.write(FIRST, &format!("{text}Paint the door green.\n"));
    drop(lock);
    assert!(start.wait().unwrap().success());
    let prompt = project.read("started");
    assert!(prompt.contains("Paint the door green."), "{prompt}");
}

#[test]
fn a_folder_goes_with_a_branch_that_the_person_renamed() {
    let project = Project::new("renamed");
    let own = "[isolation]\nuse = \"worktree\"\n[git]";
    project.change("door/.agent-clockwork/settings.toml", "[git]", own);
    project.is_started("peb-1");
    project.git(&["branch", "-m", "feat/one", "feat/first"]);
    let to = ["task", "branch", "--id", "peb-1", "--to", "feat/first"];
    let output = project.run(&to);
    assert!(output.status.success(), "{output:?}");
    let record = project.read("door/.git/worktrees/feat-one/cwk-folder");
    assert_eq!(record.lines().nth(1), Some("feat/first"));

    // A task that has the branch from its goal leaves the folder to the others.
    project.add_task("peb-3", "feat/first", "\n  \"parent\": \"peb-1\",");
    let third = "door/.agent-clockwork/tasks/peb-3.md";
    project.change(third, "\"normal\",\n", "\"normal\",\n  \"agent-started\": true,\n");
    project.change(third, ",\n  \"branch\": \"feat/first\"", "");
    project.git(&["branch", "-m", "feat/first", "feat/last"]);
    let output =
        project.run(&["task", "branch", "--id", "peb-3", "--to", "feat/other"]);
    assert!(output.status.success(), "{output:?}");
    let record = project.read("door/.git/worktrees/feat-one/cwk-folder");
    assert_eq!(record.lines().nth(1), Some("feat/first"));
}

#[test]
fn a_task_in_progress_is_not_started_again() {
    let project = Project::new("twice");
    let own = "[isolation]\nuse = \"worktree\"\n[git]";
    project.change("door/.agent-clockwork/settings.toml", "[git]", own);
    project.is_started("peb-1");
    fs::remove_file(project.top.join("started")).unwrap();
    let refusal = project.refusal("peb-1");
    assert!(refusal.contains("peb-1 is in-progress"), "{refusal}");
    assert_eq!(project.read("started"), "");
}

#[test]
fn an_agent_that_was_there_before_outlives_a_start_that_is_not_saved() {
    let project = Project::new("outlives");
    project.set_terminal("peb-1", "idle");
    let task = project.top.join(FIRST);
    project.write("meanwhile", &format!("sed -i s/new/closed/ {}", task.display()));
    let refusal = project.refusal("peb-1");
    assert!(refusal.contains("goes on"), "{refusal}");
    let sent = project.read("said");
    assert!(sent.contains("send") && !sent.contains("killed"), "{sent}");
}

#[test]
fn no_folder_is_made_where_git_cannot_name_the_others() {
    let project = Project::new("unlisted");
    project.write("bin/git", GIT_WITHOUT_LIST);
    fs::set_permissions(project.top.join("bin/git"), PermissionsExt::from_mode(0o755))
        .unwrap();
    let refusal = project.refusal("peb-1");
    assert!(refusal.contains("the list is broken"), "{refusal}");
    assert!(!project.door.join(".agent-clockwork/trees/door_cwk").exists());
}

#[test]
fn an_agent_has_the_skills_of_the_engine_and_the_project_holds_no_copies() {
    let project = Project::new("start-skills");
    project.is_started("peb-1");
    let folder = PathBuf::from(project.started_with("--plugin-dir").unwrap());
    assert!(folder.is_absolute());
    // A question goes to the board, and not into a terminal that nobody looks at.
    let denied = project.started_with("--disallowed-tools");
    assert_eq!(denied.as_deref(), Some("AskUserQuestion"));
    assert!(folder.join(".claude-plugin/plugin.json").is_file());
    for shared in ["skills", ".agents/skills"] {
        assert!(folder.join(shared).join("cwk-task-ask/SKILL.md").is_file());
    }
    // Another engine with the same number has other files, and so another folder.
    let name = folder.file_name().unwrap().to_string_lossy().into_owned();
    let digest = name.strip_prefix(concat!(env!("CARGO_PKG_VERSION"), "-")).unwrap();
    assert_eq!(digest.len(), 8);
    let project = project.top.join("door/.agent-clockwork/trees/door_cwk");
    assert!(!project.join(".claude/skills").exists());
}

#[test]
fn opencode_gets_its_model_and_the_hooks_with_the_start() {
    let project = Project::new("start-opencode");
    let settings = project.read("door/.agent-clockwork/settings.toml");
    let setup = |lines: &str| {
        let text = format!("{settings}[default]\nagent = \"opencode\"\n{lines}");
        project.write("door/.agent-clockwork/settings.toml", &text);
    };
    for model in ["qwen", "a/b#high", "/b"] {
        setup(&format!("model = \"{model}\"\n"));
        let refusal = project.refusal("peb-1");
        assert!(refusal.contains("`provider/model`"), "{model}: {refusal}");
    }
    setup("model = \"router/qwen/small\"\neffort = \"low\"\n");
    project.is_started("peb-1");
    let started = project.read("started");
    assert!(started.contains("\n--standalone\n"), "{started}");
    // It names the conversation itself, and the plugin reports the name.
    assert_eq!(project.started_with("--session"), None);

    let content = started.split("OPENCODE_CONFIG_CONTENT=").nth(1).unwrap();
    let content = content.lines().next().unwrap();
    let content: Value = serde_json::from_str(content).unwrap();
    assert_eq!(content["model"], "router/qwen/small");
    assert_eq!(content["automations"], false);
    let no_questions =
        json!([{"action": "question", "resource": "*", "effect": "deny"}]);
    assert_eq!(content["permissions"], no_questions);
    let plugin = &content["plugins"][0];
    let options =
        json!({"model": {"providerID": "router", "id": "qwen/small"}, "effort": "low"});
    assert_eq!(plugin["options"], options);
    let folder = PathBuf::from(plugin["package"].as_str().unwrap());
    assert!(folder.join("index.js").is_file());
    let skills = PathBuf::from(content["skills"][0].as_str().unwrap());
    assert!(skills.join("cwk-task-ask/SKILL.md").is_file());
    assert!(project.started_with("--prompt").is_some());

    // The plugin sends the prompt of a conversation that goes on.
    let session = "ses_one".to_string();
    let conversation = r#""conversation": {"name": "ses_one", "with": "opencode"},"#;
    let begun = format!("{conversation}\n  \"stage\": \"new\"");
    project.change(FIRST, r#""stage": "in-progress""#, &begun);
    project.is_started("peb-1");
    assert_eq!(project.started_with("--session"), Some(session.clone()));
    assert_eq!(project.started_with("--prompt"), None);
    let started = project.read("started");
    assert!(started.contains(&format!(r#""sessionID":"{session}""#)), "{started}");
}

#[test]
fn no_agent_is_started_in_a_role_that_cannot_work() {
    let project = Project::new("start-role-fault");
    fs::create_dir_all(project.door.join(".agent-clockwork/roles")).unwrap();
    let role = "---\n{\"name\": \"reviewer\", \"flow\": \"cwk-flow-paint\"}\n---\n";
    project.write("door/.agent-clockwork/roles/reviewer.md", role);
    let refusal = project.refusal("peb-1");
    assert!(refusal.contains("names cwk-flow-paint"), "{refusal}");
    assert_eq!(project.read("started"), "");
    assert!(project.read(FIRST).contains(r#""stage": "new""#));
    assert!(!project.read("machine/in-use/in-use.json").contains("peb-1"));
}
