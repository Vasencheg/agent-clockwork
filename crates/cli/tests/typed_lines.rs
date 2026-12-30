//! What a line that is not understood is answered with.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use std::env;

use project::isolated;

/// Type a line that is not understood, and return the refusal.
fn refusal(line: &[&str]) -> String {
    let cwk = env!("CARGO_BIN_EXE_cwk");
    let output = isolated(cwk, &env::temp_dir())
        .args(line)
        .env("COLUMNS", "200")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{line:?}");
    let text = String::from_utf8(output.stderr).unwrap();
    text.lines().next().unwrap().trim().to_string()
}

#[test]
fn a_near_word_is_offered() {
    let answer = refusal(&["tsak"]);
    assert_eq!(answer, "✗ there is no command `cwk tsak`. Did you mean `cwk task`?");
}

#[test]
fn an_option_without_its_value_is_named() {
    let answer = refusal(&["task", "priority", "--to"]);
    assert_eq!(answer, "✗ --to needs a value.");
}

#[test]
fn two_options_that_exclude_each_other_are_named() {
    let answer = refusal(&["task", "answer", "--yes", "--no"]);
    assert_eq!(answer, "✗ --yes and --no cannot be given together.");
}

#[test]
fn two_different_roles_are_refused() {
    let answer = refusal(&["--as", "one", "task", "lift", "--as", "two"]);
    assert_eq!(answer, "✗ --as names one in front and two at the end. Give it once.");
}

#[test]
fn an_agent_gets_the_usage_of_the_command() {
    let answer = refusal(&["ipc", "task", "ask", "--to", "dev"]);
    assert_eq!(answer, "refused: --text is missing.");
    let cwk = env!("CARGO_BIN_EXE_cwk");
    let output =
        isolated(cwk, &env::temp_dir()).args(["ipc", "task", "ask"]).output().unwrap();
    let text = String::from_utf8(output.stderr).unwrap();
    let usage = "usage: cwk ipc task ask [--id ID] --text TEXT [--to ROLE | --merge]";
    assert_eq!(text.lines().nth(1), Some(usage));
}

#[test]
fn a_command_of_the_person_is_refused_to_an_agent() {
    let is_refused = |line: &[&str]| {
        let cwk = env!("CARGO_BIN_EXE_cwk");
        let output = isolated(cwk, &env::temp_dir()).args(line).output().unwrap();
        let text = String::from_utf8(output.stderr).unwrap();
        text.contains("`cwk agent list` is for a person.")
    };
    assert!(is_refused(&["--board", "x", "ipc", "agent", "list"]));
    // Behind `--board` it is the name of a folder.
    assert!(!is_refused(&["--board", "ipc", "agent", "list"]));
}

#[test]
fn a_text_that_begins_with_a_dash_is_no_option() {
    let answer = refusal(&["task", "new", "- first\n- second"]);
    assert_eq!(answer, "✗ --role is missing.");
}

#[test]
fn the_room_and_the_terminal_of_a_task_are_not_opened_together() {
    let answer = refusal(&["room", "--id", "peb-1", "--fresh"]);
    assert_eq!(answer, "✗ --id and --fresh cannot be given together.");
}

#[test]
fn an_agent_that_guesses_a_command_is_sent_to_the_skills() {
    let answer = refusal(&["ipc", "task", "create"]);
    assert_eq!(
        answer,
        "refused: there is no command `cwk ipc task create`. Your commands are in the \
         skills: open the one for what you want to do."
    );
}

#[test]
fn an_agent_that_types_a_command_of_the_person_is_sent_to_the_skills_too() {
    let answer_to = |role: &str, line: &[&str]| {
        let cwk = env!("CARGO_BIN_EXE_cwk");
        let mut command = isolated(cwk, &env::temp_dir());
        command.args(line).env("COLUMNS", "200").env("CWK_ROLE", role);
        String::from_utf8(command.output().unwrap().stderr).unwrap()
    };
    let guessed = ["task", "checkpoint"];
    let to_agent = answer_to("developer", &guessed);
    assert!(to_agent.contains("Your commands are in the skills"), "{to_agent}");
    assert!(!to_agent.contains("--help"), "{to_agent}");
    let to_person = answer_to("", &guessed);
    assert!(to_person.contains("--help"), "{to_person}");
    assert!(!to_person.contains("skills"), "{to_person}");
}
