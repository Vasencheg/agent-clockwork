//! The examples do what their pages say, up to the point where an agent would start.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use std::fs;
use std::path::Path;

use project::Project;

/// Copy an example into the project, and return what its plan prints.
fn plan(project: &Project, example: &str) -> std::process::Output {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    for entry in fs::read_dir(examples.join(example)).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            fs::copy(&path, project.door.join(path.file_name().unwrap())).unwrap();
        }
    }
    fs::copy(env!("CARGO_BIN_EXE_cwk"), project.top.join("bin/cwk")).unwrap();
    project.command("sh").arg("plan.sh").output().unwrap()
}

#[test]
fn the_plan_of_the_clock_is_built_checked_and_merged_in_that_order() {
    let project = Project::new("example-clock");
    let output = plan(&project, "clock");
    assert!(output.status.success(), "{output:?}");
    let printed = String::from_utf8(output.stdout).unwrap();
    let ids: Vec<&str> =
        printed.split_whitespace().filter(|word| word.starts_with("peb-")).collect();
    let [build, review, merge] = ids[..] else { panic!("{printed}") };

    let next = String::from_utf8(project.run(&["motor", "next"]).stdout).unwrap();
    assert!(next.contains(build), "{next}");
    assert!(!next.contains(review) && !next.contains(merge), "{next}");
    let board = String::from_utf8(project.run(&["board"]).stdout).unwrap();
    assert!(board.contains(&format!("waits for {build}.code")), "{board}");
    assert!(board.contains(&format!("waits for {review}.result")), "{board}");
    let prompt = project.run(&["task", "prompt", "--id", build]).stdout;
    let prompt = String::from_utf8(prompt).unwrap();
    assert!(prompt.contains("silent at night"), "{prompt}");
}

#[test]
fn a_plan_ends_at_the_first_refusal() {
    let project = Project::new("example-refused");
    fs::remove_dir_all(project.door.join(".agent-clockwork")).unwrap();
    let output = plan(&project, "clock");
    assert!(!output.status.success(), "{output:?}");
    let because = String::from_utf8(output.stderr).unwrap();
    assert_eq!(because.matches('✗').count(), 1, "{because}");
}
