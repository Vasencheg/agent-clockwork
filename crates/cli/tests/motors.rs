//! What the motor does by itself: starts, restarts, and calls to the person.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use project::Project;

const TASK: &str = "door/.agent-clockwork/tasks/peb-1.md";

/// A project whose motor makes a round each second, and writes its notices to a file.
fn project(name: &str) -> Project {
    let project = Project::new(name);
    let notice = r#"echo "$1" >> "$TOP/notices""#;
    let command = format!("command = ['sh', '-c', '{notice}', 'sh']");
    let settings = format!("[motor]\nevery = 1\n[notify]\n{command}\n");
    let old = project.read("machine/settings.toml");
    project.write("machine/settings.toml", &(old + &settings));
    project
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

/// Wait until a file of the project holds the text.
fn wait_for(project: &Project, file: &str, text: &str) {
    let start = Instant::now();
    while !project.read(file).contains(text) {
        let shown = project.read(file);
        assert!(start.elapsed() < Duration::from_secs(15), "no {text} in {shown}");
        sleep(Duration::from_millis(50));
    }
}

/// Return a motor in the foreground. One that does not end fails its test, and does not
/// hold up the others.
fn motor(project: &Project) -> Command {
    let mut motor = project.command("timeout");
    motor.args(["-k", "1", "20", env!("CARGO_BIN_EXE_cwk")]);
    motor.args(["motor", "start", "--foreground"]);
    motor
}

/// Run the motor in the foreground until `ready` returns, and interrupt it. Return what
/// it printed.
fn run_motor(project: &Project, ready: impl Fn()) -> String {
    let mut motor = motor(project);
    let motor = motor.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    ready();
    let id = motor.id().to_string();
    assert!(Command::new("kill").args(["-INT", &id]).status().unwrap().success());
    let output = motor.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8([output.stdout, output.stderr].concat()).unwrap()
}

#[test]
fn one_round_starts_as_many_tasks_as_there_are_slots() {
    let project = project("motor-once");
    let report = printed(&project, &["motor", "once"]);
    assert!(report.contains("peb-1") && !report.contains("peb-2"), "{report}");
    assert!(project.read(TASK).contains("in-progress"));
    assert!(
        !project.read("door/.agent-clockwork/tasks/peb-2.md").contains("in-progress")
    );
}

#[test]
fn a_task_whose_agent_is_gone_is_started_again() {
    let project = project("motor-lost");
    project.is_started("peb-1");
    fs::remove_file(project.top.join("started")).unwrap();
    printed(&project, &["motor", "once"]);
    let task = project.read(TASK);
    assert!(task.contains(r#""agents-lost": 1"#), "{task}");
    assert!(task.contains("in-progress"), "{task}");
    assert_eq!(project.started_with("--name"), Some("peb-1".to_string()));
}

#[test]
fn the_person_is_told_once_and_the_board_shows_why() {
    let project = project("motor-tells");
    project.write("full", "");
    let shown = run_motor(&project, || {
        wait_for(&project, "notices", "peb-1");
        let board = printed(&project, &["board"]);
        assert!(board.contains("Waiting for you"), "{board}");
        assert!(board.contains("hc refused to start it: full"), "{board}");
        // Two rounds more, in which the start is refused again.
        sleep(Duration::from_millis(2300));
    });
    let notices = project.read("notices");
    assert_eq!(notices.matches("peb-1").count(), 1, "{notices}");
    assert!(shown.contains("told you"), "{shown}");
    assert!(shown.contains("the motor stopped"), "{shown}");
    // Without a motor nobody knows whether that still holds.
    let board = printed(&project, &["board"]);
    assert!(!board.contains("Waiting for you"), "{board}");
}

#[test]
fn the_person_hears_of_a_question_although_a_step_of_the_round_fails() {
    let project = project("motor-step");
    let question = r#"
  "question": {"text": "Left or right?", "to": "person"},"#;
    project.add_task("peb-3", "feat/three", question);
    let settings = project.read("machine/settings.toml");
    project
        .write("machine/settings.toml", &format!("{settings}[machine]\nslots = 1\n"));
    fs::create_dir_all(project.top.join("machine/in-use")).unwrap();
    project.write("machine/in-use/in-use.json", "no JSON");
    run_motor(&project, || {
        wait_for(&project, "notices", "Left or right?");
        // A step that fails again and again is told too.
        wait_for(&project, "notices", "in-use.json cannot be read");
    });
}

#[test]
fn the_person_hears_what_a_planner_cannot_be_told() {
    let project = project("motor-deaf");
    let goal = "\n  \"agent-started\": true,";
    project.add_task("peb-0", "feat/zero", goal);
    let file = "door/.agent-clockwork/tasks/peb-0.md";
    project.change(file, r#""stage": "new""#, r#""stage": "in-progress""#);
    project.change(file, "reviewer", "architect");
    project.add_task("peb-3", "feat/zero", "\n  \"parent\": \"peb-0\",");
    printed(&project, &["task", "halt", "--id", "peb-3", "--reason", "Left or right"]);
    project.set_terminal("peb-0", "idle");
    project.write("deaf", "");
    run_motor(&project, || {
        wait_for(&project, "notices", "Left or right");
        // Two rounds more, in which it could be told again.
        sleep(Duration::from_millis(2300));
    });
    let notices = project.read("notices");
    assert_eq!(notices.matches("Left or right").count(), 1, "{notices}");
}

#[test]
fn one_round_says_which_folder_it_removed() {
    let project = project("motor-cleared");
    let own = "[isolation]\nuse = \"worktree\"\n[git]";
    project.change("door/.agent-clockwork/settings.toml", "[git]", own);
    project.is_started("peb-1");
    project.change(TASK, "in-progress", "closed");
    let second = "door/.agent-clockwork/tasks/peb-2.md";
    project.change(second, r#""stage": "new""#, r#""stage": "closed""#);
    let shown = printed(&project, &["motor", "once"]);
    assert!(shown.contains("folder removed"), "{shown}");
}

#[test]
fn what_was_saved_is_not_refused_because_of_what_follows() {
    let project = project("saved");
    project.is_started("peb-1");
    project.write("door/.agent-clockwork/trees/door_cwk/a.c", "two\n");
    project.set_terminal("peb-1", "idle");
    fs::create_dir_all(project.door.join(".agent-clockwork/prompts")).unwrap();
    project.write("door/.agent-clockwork/prompts/stopped.md", "${NOPE}\n");
    let halt = ["task", "halt", "--id", "peb-1", "--reason", "Wait"];
    let shown = printed(&project, &halt);
    assert!(shown.contains("task halted"), "{shown}");
    assert!(shown.contains("saved, but not all") && shown.contains("NOPE"), "{shown}");
    assert!(project.read(TASK).contains("Wait"));
}

#[test]
fn a_change_says_that_it_is_not_in_the_journal() {
    let project = project("saved-journal");
    project.is_started("peb-1");
    lock_journal(&project, true);
    let halt = ["task", "halt", "--id", "peb-1", "--reason", "Wait"];
    let shown = printed(&project, &halt);
    assert!(shown.contains("saved, but not all"), "{shown}");
    assert!(shown.contains("journal.jsonl"), "{shown}");
    assert!(project.read(TASK).contains("Wait"));
}

#[test]
fn a_change_says_that_a_told_call_could_not_be_forgotten() {
    let project = project("saved-told");
    let ask = ["task", "ask", "--id", "peb-1", "--text", "Which LED?"];
    printed(&project, &[&ask[..], &["--as", "reviewer"]].concat());
    run_motor(&project, || wait_for(&project, "notices", "Which LED?"));
    let lock = project.door.join(".agent-clockwork/motor/told.json.lock");
    fs::remove_file(&lock).unwrap();
    fs::create_dir(&lock).unwrap();
    let answer = ["task", "answer", "--id", "peb-1", "--text", "Green"];
    let shown = printed(&project, &answer);
    assert!(shown.contains("saved, but not all"), "{shown}");
    assert!(shown.contains("told.json"), "{shown}");
}

#[test]
fn a_folder_that_was_removed_is_written_down_before_a_later_fault() {
    let project = project("motor-order");
    let own = "[isolation]\nuse = \"worktree\"\n[git]\ndelete_empty_branches = true";
    project.change("door/.agent-clockwork/settings.toml", "[git]", own);
    project.is_started("peb-1");
    project.change(TASK, "in-progress", "closed");
    let second = "door/.agent-clockwork/tasks/peb-2.md";
    project.change(second, r#""stage": "new""#, r#""stage": "closed""#);
    break_git(&project, "\"merge-base --is-ancestor\"*");
    let output = project.run(&["motor", "once"]);
    let shown = String::from_utf8([output.stdout, output.stderr].concat()).unwrap();
    assert!(shown.contains("the disk is broken"), "{shown}");
    let journal = project.read("door/.agent-clockwork/journal.jsonl");
    assert!(journal.contains("folder removed"), "{journal}");
    assert!(project.git(&["branch"]).contains("feat/one"));
}

#[test]
fn the_person_hears_of_an_agent_that_runs_on_without_its_terminal() {
    let project = project("motor-left");
    project.is_started("peb-1");
    project.set_terminal("peb-1", "working");
    let second = "door/.agent-clockwork/tasks/peb-2.md";
    project.change(second, r#""stage": "new""#, r#""stage": "closed""#);
    // It waits for a line, and is started again as soon as it is ended.
    project.write("bin/claude", "#!/bin/sh\nread _\n");
    let endless_script = "while [ -d \"$TOP\" ]; do \"$TOP/bin/claude\"; done";
    let shown = run_motor(&project, || {
        wait_for(&project, "door/.agent-clockwork/journal.jsonl", "motor started");
        // One whose end cannot be written down counts as one that runs on.
        lock_journal(&project, true);
        let mut script = project.command("timeout");
        script.args(["20", "sh", "-c", endless_script]).stdin(Stdio::piped());
        script.env("CWK_BOARD", project.door.join(".agent-clockwork"));
        let mut script = script.env("CWK_TASK_ID", "peb-1").spawn().unwrap();
        fs::remove_file(project.top.join("terminal-peb-1")).unwrap();
        wait_for(&project, "notices", "journal.jsonl");
        script.kill().unwrap();
        script.wait().unwrap();
        lock_journal(&project, false);
    });
    assert!(shown.contains("journal.jsonl"), "{shown}");
    // Another agent beside it would write in the same files.
    assert!(!shown.contains("back to new"), "{shown}");
    let notices = project.read("notices");
    assert!(!notices.contains("a part of each round"), "{notices}");
}

#[test]
fn what_was_told_is_not_told_again_after_a_round_without_starts() {
    let project = project("motor-busy");
    let settings = project.read("machine/settings.toml");
    project
        .write("machine/settings.toml", &format!("{settings}[machine]\nslots = 1\n"));
    project.write("full", "");
    let is_refused =
        || project.read("door/.agent-clockwork/motor/refused.json").contains("peb-1");
    run_motor(&project, || {
        wait_for(&project, "notices", "peb-1");
        // Another project has the lock longer than a round waits for it.
        let folder = fs::File::open(project.top.join("machine/in-use")).unwrap();
        folder.lock().unwrap();
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(7500) {
            assert!(is_refused(), "the refusal was forgotten");
            sleep(Duration::from_millis(50));
        }
        // Nothing can start as long as that lasts, so the person hears of it.
        wait_for(&project, "notices", "another project is starting an agent");
    });
    assert_eq!(project.read("notices").matches("peb-1").count(), 1);
}

#[test]
fn a_motor_in_the_background_is_the_only_one() {
    let project = project("motor-background");
    let started = printed(&project, &["motor", "start"]);
    assert!(started.contains("the motor is running since"), "{started}");
    for words in [&["motor", "start"][..], &["motor", "once"]] {
        let refusal = refusal(&project, words);
        assert!(refusal.contains("a motor is already running"), "{refusal}");
    }
    wait_for(&project, "door/.agent-clockwork/motor/log", "peb-1");
    printed(&project, &["motor", "stop"]);
    let status = printed(&project, &["motor", "status"]);
    assert!(status.contains("no motor is running"), "{status}");
    assert!(refusal(&project, &["motor", "stop"]).contains("no motor is running"));
    let journal = project.read("door/.agent-clockwork/journal.jsonl");
    assert!(journal.contains("motor"), "{journal}");
}

#[test]
fn a_motor_does_not_start_with_a_broken_setting() {
    let project = project("motor-broken");
    project.change("machine/settings.toml", "every = 1", "every = 0");
    let output = motor(&project).output().unwrap();
    // It ends by itself, and is not ended by the limit.
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let refusal = String::from_utf8(output.stderr).unwrap();
    assert!(refusal.contains("motor.every"), "{refusal}");
}

#[test]
fn a_misspelt_setting_of_the_agents_is_said_before_the_motor_starts_one() {
    let project = project("motors-misspelt");
    let settings = project.read("machine/settings.toml");
    let misspelt = format!("{settings}\n[default]\nmodle = \"haiku\"\n");
    project.write("machine/settings.toml", &misspelt);
    for words in [&["motor", "next"][..], &["motor", "start"], &["motor", "once"]] {
        assert!(refusal(&project, words).contains("'modle'"), "{words:?}");
    }
}

#[test]
fn a_watched_board_needs_a_terminal() {
    let project = project("motor-watch");
    let refusal = refusal(&project, &["board", "--watch"]);
    assert!(refusal.contains("needs a terminal"), "{refusal}");
}

#[test]
fn an_agent_hears_once_of_a_stop_that_a_round_sees_too() {
    let project = project("motor-stop");
    project.is_started("peb-1");
    project.write("door/.agent-clockwork/trees/door_cwk/a.c", "two\n");
    project.set_terminal("peb-1", "idle");
    // A round begins while the command that stops the task tells the agent.
    let round = format!(
        "rm \"$TOP/meanwhile\"\n({} motor once; touch \"$TOP/done\") >\"$TOP/round\" 2>&1 &\n\
         sleep 1\n",
        env!("CARGO_BIN_EXE_cwk")
    );
    project.write("meanwhile", &round);
    printed(&project, &["task", "halt", "--id", "peb-1", "--reason", "Not now"]);
    let start = Instant::now();
    while !project.top.join("done").exists() {
        assert!(start.elapsed() < Duration::from_secs(15), "the round does not end");
        sleep(Duration::from_millis(50));
    }
    let messages = project.read("said");
    assert_eq!(messages.matches("send --json peb-1").count(), 1, "{messages}");
}

#[test]
fn the_room_is_not_told_what_it_heard_while_the_person_was_told() {
    let project = project("motor-room");
    let question = "\n  \"question\": {\"text\": \"Left?\", \"to\": \"person\"},";
    project.add_task("peb-0", "feat/zero", question);
    project.add_task("peb-3", "feat/three", "");
    project.change("door/.agent-clockwork/tasks/peb-3.md", "reviewer", "architect");
    printed(&project, &["room"]);
    let room = project.started_with("--name").unwrap();
    project.set_terminal(&room, "idle");
    // The notice takes a while, and the person stops and lifts a task meanwhile.
    let cwk = env!("CARGO_BIN_EXE_cwk");
    let notice = format!(
        "#!/bin/sh\necho \"$1\" >> \"$TOP/notices\"\nmkdir \"$TOP/once\" || exit 0\n\
         {cwk} task halt --id peb-3 --reason Wait\n{cwk} task lift --id peb-3\n"
    );
    project.write("bin/notice", &notice);
    let settings = project.read("machine/settings.toml");
    let command = settings.lines().find(|line| line.starts_with("command")).unwrap();
    let path = project.top.join("bin/notice").display().to_string();
    let own = format!("command = ['sh', '{path}']\n[machine]\nslots = 1");
    project.write("machine/settings.toml", &settings.replace(command, &own));
    run_motor(&project, || {
        wait_for(&project, "said", "peb-3");
        // Two rounds more, in which it could be told again.
        sleep(Duration::from_millis(2300));
    });
    let messages = project.read("said");
    let sent = messages.lines().filter(|line| line.starts_with("send "));
    assert_eq!(sent.count(), 1, "{messages}");
}

#[test]
fn it_is_said_why_the_planner_in_the_room_is_not_told() {
    for (state, reason) in [("blocked", "at a dialog"), ("error", "on an error")] {
        let project = project(&format!("motor-room-{state}"));
        project.add_task("peb-3", "feat/three", "");
        project.change("door/.agent-clockwork/tasks/peb-3.md", "reviewer", "architect");
        printed(&project, &["room"]);
        let room = project.started_with("--name").unwrap();
        project.set_terminal(&room, state);
        printed(&project, &["task", "halt", "--id", "peb-3", "--reason", "Wait"]);
        printed(&project, &["task", "lift", "--id", "peb-3"]);
        let output = project.run(&["motor", "once"]);
        let shown = String::from_utf8(output.stdout).unwrap();
        let words: Vec<&str> = shown.split_whitespace().collect();
        let shown = words.join(" ");
        assert!(shown.contains("in the room cannot be told"), "{shown}");
        assert!(shown.contains(reason), "{shown}");
    }
}

#[test]
fn an_agent_hears_of_a_second_stop_for_the_same_reason() {
    let project = project("motor-again");
    project.is_started("peb-1");
    project.write("door/.agent-clockwork/trees/door_cwk/a.c", "two\n");
    project.set_terminal("peb-1", "idle");
    let stop = ["task", "halt", "--id", "peb-1", "--reason", "Not now"];
    printed(&project, &stop);
    printed(&project, &["task", "lift", "--id", "peb-1"]);
    project.is_started("peb-1");
    printed(&project, &stop);
    let messages = project.read("said");
    assert_eq!(messages.matches("is stopped: Not now").count(), 2, "{messages}");
}

#[test]
fn a_motor_in_the_background_says_why_it_did_not_begin() {
    let project = project("motor-refused");
    // The settings break after they were checked, when the host is asked.
    let host = project.read("bin/hc");
    let broken =
        "#!/bin/sh\nsed -i 's/^every = 1/every = 0/' \"$TOP/machine/settings.toml\"\n";
    project.write("bin/hc", &host.replacen("#!/bin/sh\n", broken, 1));
    let refusal = refusal(&project, &["motor", "start"]);
    assert_eq!(refusal.matches('✗').count(), 1, "{refusal}");
    assert!(refusal.contains("motor.every"), "{refusal}");
    assert!(!project.top.join("door/.agent-clockwork/motor/not-started.json").exists());
}

#[test]
fn an_agent_is_not_given_a_command_of_the_person() {
    let project = project("motor-reader");
    project.add_task("peb-3", "feat/three", "");
    project.change("door/.agent-clockwork/tasks/peb-3.md", "reviewer", "architect");
    printed(&project, &["room"]);
    // Its agent is gone, and no motor runs to start it with the news.
    let lift = |front: &[&str]| {
        printed(&project, &["task", "halt", "--id", "peb-3", "--reason", "Wait"]);
        printed(&project, &[front, &["task", "lift", "--id", "peb-3"]].concat())
    };
    let of_person = lift(&[]);
    assert!(of_person.contains("To open it: `cwk room`"), "{of_person}");
    let of_agent = lift(&["ipc", "--as", "architect"]);
    assert!(of_agent.contains("agent not told"), "{of_agent}");
    assert!(!of_agent.contains("`cwk room`"), "{of_agent}");
}

#[test]
fn what_is_refused_in_the_terminal_of_an_agent_names_no_command_of_the_person() {
    let project = project("motor-agent-terminal");
    let line = ["task", "show", "--id", "peb-99"];
    assert!(refusal(&project, &line).contains("`cwk board`"));
    let mut command = project.command(env!("CARGO_BIN_EXE_cwk"));
    let output = command.args(line).env("CWK_ROLE", "developer").output().unwrap();
    let of_agent = String::from_utf8(output.stderr).unwrap();
    assert!(of_agent.contains("Check the ID."), "{of_agent}");
    assert!(!of_agent.contains("`cwk "), "{of_agent}");
}

#[test]
fn a_task_whose_role_cannot_work_leaves_its_slot_to_the_next_one() {
    let project = project("motor-role-fault");
    let waiting = project.read(TASK);
    for id in ["peb-1", "peb-2"] {
        let file = format!("door/.agent-clockwork/tasks/{id}.md");
        project.change(&file, r#""stage": "new""#, r#""stage": "closed""#);
    }
    let sound = "door/.agent-clockwork/tasks/peb-4.md";
    run_motor(&project, || {
        // The role breaks while the motor runs. At its start it would refuse.
        wait_for(&project, "door/.agent-clockwork/journal.jsonl", "motor started");
        fs::create_dir_all(project.door.join(".agent-clockwork/roles")).unwrap();
        let role = "---\n{\"name\": \"painter\", \"flow\": \"cwk-flow-paint\"}\n---\n";
        project.write("door/.agent-clockwork/roles/painter.md", role);
        let broken = waiting.replace("peb-1", "peb-3").replace("reviewer", "painter");
        project.write("door/.agent-clockwork/tasks/peb-3.md", &broken);
        project.write(sound, &waiting.replace("peb-1", "peb-4"));
        wait_for(&project, sound, "in-progress");
        wait_for(&project, "notices", "names cwk-flow-paint");
        // The next rounds do not say it again.
        sleep(Duration::from_millis(2500));
    });
    let notices = project.read("notices");
    assert_eq!(notices.matches("names cwk-flow-paint").count(), 1, "{notices}");
    assert!(!project.read("started").contains("peb-3"));
    let next = printed(&project, &["motor", "next"]);
    assert!(next.contains("peb-3 does not start"), "{next}");
}

#[test]
fn a_round_says_what_was_not_done_after_a_lost_agent() {
    let project = project("motor-journal");
    project.is_started("peb-1");
    project.write("full", "");
    lock_journal(&project, true);
    let output = project.run(&["motor", "once"]);
    let printed = String::from_utf8([output.stdout, output.stderr].concat()).unwrap();
    assert!(printed.contains("back to new"), "{printed}");
    assert!(printed.contains("journal.jsonl"), "{printed}");
}

/// Put a git before the real one that has a fault at commands like `pattern`.
fn break_git(project: &Project, pattern: &str) {
    let script = format!(
        "#!/bin/sh\ncase \"$*\" in\n{pattern}) echo \"the disk is broken\" >&2; \
         exit 128;;\nesac\nPATH=${{PATH#*:}}\nexec git \"$@\"\n"
    );
    project.write("bin/git", &script);
    let program = project.top.join("bin/git");
    fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Let nothing be written in the journal of the board, or let it be written again.
fn lock_journal(project: &Project, is_locked: bool) {
    let journal = project.door.join(".agent-clockwork/journal.jsonl");
    let mode = if is_locked { 0o444 } else { 0o644 };
    fs::set_permissions(&journal, fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn a_damaged_branch_holds_only_its_own_task() {
    let project = project("motor-branch");
    break_git(&project, "\"rev-parse --verify\"*feat/one*");
    let output = project.run(&["motor", "once"]);
    let printed = String::from_utf8([output.stdout, output.stderr].concat()).unwrap();
    assert!(project.read(TASK).contains(r#""stage": "new""#), "{printed}");
    let second = project.read("door/.agent-clockwork/tasks/peb-2.md");
    assert!(second.contains("in-progress"), "{printed}");
    let board = project.run(&["board"]);
    let shown = String::from_utf8(board.stdout).unwrap();
    assert!(shown.contains("Waiting for you"), "{shown}");
    assert!(shown.contains("the disk is broken"), "{shown}");
}

#[test]
fn git_that_cannot_say_how_a_branch_is_called_now_holds_its_task() {
    let project = project("motor-renames");
    // Its work is on a branch that is not there under this name.
    let begun = r#""steps": [{"said": "Write it", "commit": "a1"}], "branch""#;
    project.change(TASK, r#""branch""#, begun);
    break_git(&project, "reflog*");
    let next = project.run(&["motor", "next"]);
    let shown = String::from_utf8([next.stdout, next.stderr].concat()).unwrap();
    assert!(shown.contains("the disk is broken"), "{shown}");
}

#[test]
fn a_wrong_time_between_rounds_is_told_as_what_it_is() {
    let project = project("motor-every");
    run_motor(&project, || {
        wait_for(&project, "started", "peb-1");
        project.change("machine/settings.toml", "every = 1", "every = 0");
        wait_for(&project, "notices", "a part of each round of the motor fails");
    });
    let notices = project.read("notices");
    assert!(notices.contains("See: the terminal of the motor"), "{notices}");
}

#[test]
fn the_room_gets_no_agent_in_a_role_that_does_not_plan_any_more() {
    let project = project("motor-demoted");
    printed(&project, &["room", "--role", "architect"]);
    fs::remove_file(project.top.join("started")).unwrap();
    fs::create_dir_all(project.door.join(".agent-clockwork/roles")).unwrap();
    let fields = r#""name": "architect", "flow": "cwk-flow-implementer""#;
    let role = format!("---\n{{{fields}}}\n---\nNo planner.\n");
    project.write("door/.agent-clockwork/roles/architect.md", &role);
    for name in ["peb-1", "peb-2"] {
        let file = format!("door/.agent-clockwork/tasks/{name}.md");
        project.change(&file, "reviewer", "architect");
    }
    run_motor(&project, || {
        wait_for(&project, "notices", "waits to be planned");
    });
    let started = project.read("started");
    assert!(!started.contains("CWK_ROOM=room-"), "{started}");
}
