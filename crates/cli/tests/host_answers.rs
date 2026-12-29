//! What the engine makes of the answers of `hc`, also of those that are no answer at
//! all. `hc` is a small script here that says what a test has written down.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use project::Project;

/// Says the same to each command, with a code of its own. While a file `empty` is
/// there, it has no terminals.
const HC: &str = "#!/bin/sh
[ $1 = exec ] && exit 0
if [ $1 = get ] && [ -f \"$TOP/empty\" ]; then
    echo '{\"error\": {\"kind\": \"not_found\"}}'
    exit 1
fi
cat \"$TOP/errors\" >&2
cat \"$TOP/answer\"
exit $(cat \"$TOP/code\")
";

fn project(name: &str) -> Project {
    let project = Project::new(name);
    // The file is there and can be run already.
    project.write("bin/hc", HC);
    project
}

fn let_hc_say(project: &Project, answer: &str, errors: &str, code: u8) {
    let board = project.door.join(".agent-clockwork").display().to_string();
    project.write("answer", &answer.replace("BOARD", &board));
    project.write("errors", errors);
    project.write("code", &code.to_string());
}

/// Return what is shown of the agent on a task in progress.
fn agent_of(project: &Project) -> String {
    let output = project.run(&["task", "show", "--id", "peb-1"]);
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn how_an_agent_does_is_read_from_the_answer() {
    let project = project("host-status");
    let task = "door/.agent-clockwork/tasks/peb-1.md";
    project.change(task, r#""stage": "new""#, r#""stage": "in-progress""#);
    let live = |status: &str| {
        let known = r#""state": "live", "labels": {"board": "BOARD"}, "turn": 2"#;
        format!(r#"{{{known}, "status": {status}}}"#)
    };
    let refused = r#"{"error": {"kind": "KIND", "message": "locked", "hint": "wait"}}"#;
    let ended = r#"{"state": "exited", "reason": "crashed", "exit_code": 3,
        "labels": {"board": "BOARD"}}"#
        .replace('\n', " ");
    let cases = [
        (live(r#"{"state": "working"}"#), "", 0, "working"),
        (live(r#"{"state": "napping"}"#), "", 0, "unknown agent state 'napping'"),
        (ended, "", 0, "crashed"),
        (refused.to_string(), "", 1, "would not say how peb-1 is doing: locked. wait"),
        // A line before the answer does not hide it, nor does the other output.
        (String::new(), &format!("busy\n{refused}"), 1, "locked. wait"),
        ("what?".to_string(), "", 0, "understands about peb-1: what?"),
        (String::new(), "broken\n", 1, "understands about peb-1: broken"),
        ("{}".to_string(), "", 0, "understands about peb-1: {}"),
    ];
    for (answer, errors, code, expected) in cases {
        let_hc_say(&project, &answer, errors, code);
        let shown = agent_of(&project);
        assert!(shown.contains(expected), "{answer} {errors}\n{expected}\n{shown}");
    }
    // One that is not found, or belongs to another board, is no agent of this task.
    let elsewhere = live(r#"{"state": "working"}"#).replace("BOARD", "/elsewhere");
    for answer in [refused.replace("KIND", "not_found"), elsewhere] {
        let_hc_say(&project, &answer, "", 0);
        let shown = agent_of(&project);
        assert!(!shown.contains("working") && !shown.contains("locked"), "{shown}");
    }
}

#[test]
fn a_start_that_hc_did_not_make_is_refused_with_its_words() {
    let project = project("host-start");
    project.write("empty", "");
    let cases = [
        (r#"{"error": {"message": "full"}}"#, "", 1, "refused to start it: full"),
        ("", "no room\n", 4, "came back with 4 and did not say why: no room"),
        ("", "", 4, "came back with 4 and did not say why."),
        ("{}", "", 0, "this answer has no name in it"),
    ];
    for (answer, errors, code, expected) in cases {
        let_hc_say(&project, answer, errors, code);
        let refusal = project.refusal("peb-1");
        assert!(refusal.contains(expected), "{expected}\n{refusal}");
    }
}
