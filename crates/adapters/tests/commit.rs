//! What is not committed for an agent.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;
use std::{env, fs, process};

use cwk_adapters::git::Checkout;

fn git(folder: &Path, line: &str) {
    let who = ["-c", "user.name=ann", "-c", "user.email=ann@example.com"];
    let mut command = Command::new("git");
    command.args(who).args(line.split(' ')).current_dir(folder);
    // The settings of the developer could ask for a signature, or call a hook.
    command.envs([("GIT_CONFIG_GLOBAL", "/dev/null"), ("GIT_CONFIG_NOSYSTEM", "1")]);
    // A merge with a conflict fails, and that is wanted here.
    command.output().unwrap();
}

#[test]
fn a_conflict_is_seen_in_a_file_with_an_odd_name() {
    let folder = env::temp_dir().join(format!("cwk-commit-{}", process::id()));
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join(OsStr::from_bytes(b"n\xff.c"));
    git(&folder, "init -q -b main");
    let commit = |text: &str| {
        fs::write(&file, text).unwrap();
        git(&folder, "add -A");
        git(&folder, "commit -q -m x");
    };
    commit("one\n");
    git(&folder, "switch -q -c other");
    commit("two\n");
    git(&folder, "switch -q main");
    commit("three\n");
    git(&folder, "merge -q other");
    let merged = fs::read_to_string(&file).unwrap();
    let checkout =
        Checkout { folder: folder.clone(), board_name: ".agent-clockwork".to_string() };
    let refusal = checkout.commit("Merge", &[]);
    fs::remove_dir_all(&folder).unwrap();
    assert!(merged.contains("<<<<<<< "), "{merged}");
    let refusal = refusal.unwrap_err().to_string();
    assert!(refusal.contains("still has conflict marks"), "{refusal}");
}
