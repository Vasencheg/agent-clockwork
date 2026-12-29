//! Tell the compiler which commit the engine is built from. It is asked again when a
//! commit was made or a source file changed.

use std::process::Command;

fn main() {
    for path in ["../adapters", "../application", "../cli", "../domain"] {
        println!("cargo:rerun-if-changed={path}/src");
    }
    for path in ["../operations/src", "../presenters/src", "../../assets"] {
        println!("cargo:rerun-if-changed={path}");
    }
    if let Some(log) = answer_of_git(&["rev-parse", "--git-path", "logs/HEAD"]) {
        println!("cargo:rerun-if-changed={log}");
    }
    if let Some(commit) = answer_of_git(&["rev-parse", "--short", "HEAD"]) {
        let status = answer_of_git(&["status", "--porcelain", "--", "../.."]);
        let is_clean = status.is_some_and(|status| status.is_empty());
        println!("cargo:rustc-env=CWK_COMMIT={commit}");
        let answer = if is_clean { "no" } else { "yes" };
        println!("cargo:rustc-env=CWK_HAS_CHANGES={answer}");
    }
}

/// Return what git prints, or `None` where it fails.
fn answer_of_git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let printed = String::from_utf8(output.stdout).ok()?;
    output.status.success().then(|| printed.trim().to_string())
}
