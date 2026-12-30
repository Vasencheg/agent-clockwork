//! How roles come from a folder or a repository onto a board.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use project::Project;

const BOARD: &str = "door/.agent-clockwork";

/// Put a file of a role into a folder beside the project.
fn offer(
    project: &Project,
    folder: &str,
    name: &str,
    description: &str,
    options: &str,
) {
    fs::create_dir_all(project.top.join(folder)).unwrap();
    let text = format!(
        "---\n{{\"name\": \"{name}\", \"description\": \"{description}\", \
         \"flow\": \"cwk-flow-implementer\"{options}}}\n---\n\nDo it.\n"
    );
    project.write(&format!("{folder}/{name}.md"), &text);
}

/// Install roles from the folder `shelf` beside the project.
fn install(project: &Project, options: &[&str]) -> String {
    let words = [&["role", "install", "--from", "../shelf"], options].concat();
    let output = project.run(&words);
    assert!(output.status.success(), "{output:?}");
    flat(&output.stdout)
}

fn refusal(project: &Project, options: &[&str]) -> String {
    let words = [&["role", "install", "--from", "../shelf"], options].concat();
    let output = project.run(&words);
    assert!(!output.status.success(), "{output:?}");
    flat(&output.stderr)
}

/// Return a text without the breaks of its lines.
fn flat(text: &[u8]) -> String {
    String::from_utf8_lossy(text).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn has_role(project: &Project, name: &str) -> bool {
    project.top.join(format!("{BOARD}/roles/{name}.md")).exists()
}

#[test]
fn the_roles_of_a_folder_are_taken_and_can_be_given_work() {
    let project = Project::new("install-folder");
    offer(&project, "shelf", "painter", "Paints doors", "");
    offer(&project, "shelf", "plumber", "Lays pipes", "");
    project.write("shelf/README.md", "# Not a role\n");
    project.write("shelf/SKILL.md", "---\nname: not-a-role\n---\n");
    let shown = install(&project, &[]);
    assert!(shown.contains("painter: Paints doors"), "{shown}");
    let offered = project.read("shelf/painter.md");
    assert_eq!(project.read(&format!("{BOARD}/roles/painter.md")), offered);
    assert!(has_role(&project, "plumber"));
    let task = ["task", "new", "Paint", "--role", "painter", "--branch", "feat/paint"];
    assert!(project.run(&task).status.success());
    assert!(install(&project, &[]).contains("painter is there already"));
}

#[test]
fn one_role_or_one_folder_is_taken_of_a_repository() {
    let project = Project::new("install-repository");
    offer(&project, "shelf/house", "painter", "Paints doors", "");
    offer(&project, "shelf/garden", "gardener", "Cuts grass", "");
    let git = |words: &[&str]| {
        let mut git = project.command("git");
        let shelf = project.top.join("shelf");
        assert!(git.current_dir(shelf).args(words).status().unwrap().success());
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["-c", "user.name=a", "-c", "user.email=a@b", "commit", "-qm", "Begin"]);
    let address = format!("file://{}", project.top.join("shelf").display());
    let from = |options: &[&str]| {
        project.run(&[&["role", "install", "--from", &address], options].concat())
    };
    let refused = from(&[]);
    assert!(!refused.status.success());
    let because = flat(&refused.stderr);
    assert!(because.contains("several folders: garden, house"), "{because}");
    assert!(from(&["--folder", "house"]).status.success());
    assert!(has_role(&project, "painter") && !has_role(&project, "gardener"));
    assert!(from(&["--id", "gardener"]).status.success());
    assert!(has_role(&project, "gardener"));
}

#[test]
fn a_folder_outside_of_the_source_is_not_read() {
    let project = Project::new("install-outside");
    offer(&project, "shelf", "painter", "Paints doors", "");
    offer(&project, "cellar", "plumber", "Lays pipes", "");
    std::os::unix::fs::symlink("../cellar", project.top.join("shelf/pipes")).unwrap();
    for folder in ["../cellar", "pipes"] {
        let because = refusal(&project, &["--folder", folder]);
        assert!(because.contains("there is no folder"), "{because}");
    }
    install(&project, &[]);
    assert!(!has_role(&project, "plumber"));
}

#[test]
fn a_role_that_cannot_work_keeps_the_others_away_too() {
    let project = Project::new("install-broken");
    offer(&project, "shelf", "painter", "Paints doors", "");
    offer(&project, "shelf", "plumber", "Lays pipes", ", \"skills\": [\"cwk-pipe\"]");
    let because = refusal(&project, &[]);
    assert!(because.contains("names cwk-pipe"), "{because}");
    assert!(!has_role(&project, "painter"));
}

#[test]
fn a_role_with_a_known_name_is_replaced_only_when_the_person_says_so() {
    let project = Project::new("install-again");
    offer(&project, "shelf", "painter", "Paints doors", "");
    install(&project, &[]);
    let own = format!("{BOARD}/roles/painter.md");
    project.change(&own, "Do it.", "Do it in blue.");
    let because = refusal(&project, &[]);
    assert!(because.contains("not the same: painter"), "{because}");
    assert!(project.read(&own).contains("in blue"));
    install(&project, &["--replace"]);
    assert!(!project.read(&own).contains("in blue"));
    // Those of the engine are not replaced in passing either.
    offer(&project, "shelf", "reviewer", "Looks away", "");
    assert!(refusal(&project, &[]).contains("not the same: reviewer"));
}

#[test]
fn the_person_is_told_what_a_role_may_do() {
    let project = Project::new("install-rights");
    let options = ", \"plans\": true, \"git\": [\"push\"]";
    offer(&project, "shelf", "painter", "Paints doors", options);
    let shown = install(&project, &[]);
    assert!(shown.contains("painter may: plan the work, git push"), "{shown}");
}

#[test]
fn a_file_that_describes_another_role_is_not_overwritten() {
    let project = Project::new("install-file-name");
    offer(&project, "shelf", "plumber", "Lays pipes", "");
    install(&project, &[]);
    let roles = project.top.join(BOARD).join("roles");
    fs::rename(roles.join("plumber.md"), roles.join("painter.md")).unwrap();
    offer(&project, "shelf", "carpenter", "Builds doors", "");
    offer(&project, "shelf", "painter", "Paints doors", "");
    for options in [&[][..], &["--replace"]] {
        let because = refusal(&project, options);
        assert!(because.contains("describes the role plumber"), "{because}");
    }
    assert!(project.read(&format!("{BOARD}/roles/painter.md")).contains("Lays pipes"));
    assert!(!has_role(&project, "carpenter"));
}

#[test]
fn a_role_that_cannot_be_written_takes_the_others_back() {
    let project = Project::new("install-unwritten");
    offer(&project, "shelf", "painter", "Paints doors", "");
    // No file can have a name as long as this.
    let long_name = "p".repeat(260);
    let text = project.read("shelf/painter.md").replace("painter", &long_name);
    project.write("shelf/second.md", &text);
    refusal(&project, &[]);
    assert!(!has_role(&project, "painter"));
}

#[test]
fn roles_that_were_taken_are_not_refused_because_of_the_journal() {
    let project = Project::new("install-journal");
    offer(&project, "shelf", "painter", "Paints doors", "");
    fs::create_dir(project.top.join(BOARD).join("journal.jsonl")).unwrap();
    let shown = install(&project, &[]);
    assert!(shown.contains("that was not written down"), "{shown}");
    assert!(has_role(&project, "painter"));
}

#[test]
fn a_repository_cannot_have_a_program_of_the_person_run() {
    let project = Project::new("install-filter");
    offer(&project, "shelf", "painter", "Paints doors", "");
    project.write("shelf/.gitattributes", "*.md filter=mark\n");
    let mark = project.top.join("was-run");
    let git = |folder: &str, words: &[&str]| {
        let mut git = project.command("git");
        let folder = project.top.join(folder);
        assert!(git.current_dir(folder).args(words).status().unwrap().success());
    };
    git("shelf", &["init", "-q"]);
    git("shelf", &["add", "."]);
    let commit =
        ["-c", "user.name=a", "-c", "user.email=a@b", "commit", "-qm", "Begin"];
    git("shelf", &commit);
    let program = format!("touch {}; cat", mark.display());
    git("shelf", &["config", "--global", "filter.mark.smudge", &program]);
    let hooks = project.top.join("hooks");
    fs::create_dir(&hooks).unwrap();
    let hook = hooks.join("post-checkout");
    fs::write(&hook, format!("#!/bin/sh\ntouch {}\n", mark.display())).unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let hooks = hooks.display().to_string();
    git("shelf", &["config", "--global", "core.hooksPath", &hooks]);
    // Such a clone does run both, or this test would see nothing.
    git(".", &["clone", "-q", "shelf", "ordinary"]);
    assert!(mark.exists());
    fs::remove_file(&mark).unwrap();
    let address = format!("file://{}", project.top.join("shelf").display());
    let output = project.run(&["role", "install", "--from", &address]);
    assert!(output.status.success(), "{output:?}");
    assert!(has_role(&project, "painter"));
    assert!(!mark.exists());
}

#[test]
fn an_agent_takes_no_roles_from_outside() {
    let project = Project::new("install-agent");
    offer(&project, "shelf", "painter", "Paints doors", "");
    let because = refusal(&project, &["--as", "architect"]);
    assert!(because.contains("only the person"), "{because}");
    // It is refused before anything is fetched.
    let nowhere = ["role", "install", "--from", "../nowhere", "--as", "architect"];
    let because = flat(&project.run(&nowhere).stderr);
    assert!(because.contains("only the person"), "{because}");
    assert!(!has_role(&project, "painter"));
}
