//! Which settings are refused before a change is saved.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod project;

use project::Project;

/// Return the refusal of a board with these settings.
fn refusal(name: &str, text: &str) -> String {
    let project = Project::new(&format!("settings-{name}"));
    project.write("door/.agent-clockwork/settings.toml", text);
    let output = project.run(&["settings", "show"]);
    assert!(!output.status.success(), "{output:?}");
    let refusal = String::from_utf8(output.stderr).unwrap();
    refusal.trim().trim_start_matches("✗ ").to_string()
}

#[test]
fn a_misspelt_key_is_refused_with_those_there_are() {
    assert_eq!(
        refusal("key", "[worktree]\nmax = 2"),
        "`worktree` in settings has an unknown key 'max'. Known: place, prefix, \
         max_folders, trust."
    );
}

#[test]
fn a_count_of_nothing_is_refused() {
    assert_eq!(
        refusal("count", "[worktree]\nmax_folders = 0"),
        "`worktree.max_folders` in settings has to be a whole number, at least 1, and \
         not 0."
    );
}

#[test]
fn a_prefix_with_a_slash_cannot_name_a_folder() {
    let answer = refusal("prefix", "[worktree]\nprefix = \"a/b\"");
    assert!(answer.contains("is 'a/b', which cannot name a folder"));
}

#[test]
fn a_switch_takes_true_or_false() {
    let answer = refusal("switch", "[git]\ndelete_empty_branches = \"yes\"");
    assert_eq!(
        answer,
        "`git.delete_empty_branches` in settings has to be true or false."
    );
}

#[test]
fn a_host_nobody_knows_is_refused() {
    let answer = refusal("host", "[host]\nuse = \"no\"");
    assert!(answer.starts_with("`host.use` in settings is 'no', which is not known."));
}

#[test]
fn a_home_of_another_person_is_not_guessed() {
    let answer = refusal("home", "[worktree]\nplace = \"~ann/trees\"");
    assert!(answer.contains("the home of another person"), "{answer}");
}
