//! Refuse to send a board to the repository of the code.
//!
//! `git push --all` and `git push --mirror` send every branch, and that of the board is
//! one of them. Only a hook of git can stop that. A hook that the project has already
//! is left as it is.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use cwk_domain::failure::Result;

use crate::board_history::BRANCH;
use crate::git::{self, Checkout};
use crate::store::{file_failure, read_text, write_text};

/// Tells the hook of the engine from one of the project.
const MARK: &str = "# Agent Clockwork:";

/// Install the hook. Return whether the board is guarded then.
pub fn install(project: &Checkout) -> Result<bool> {
    let folder = &project.folder;
    if git::answer(folder, &["config", "--get", "core.hooksPath"])?.is_some() {
        return Ok(false);
    }
    let path = git::line(folder, &["rev-parse", "--git-path", "hooks/pre-push"])?;
    let path = folder.join(path);
    if path.exists() && !read_text(&path)?.contains(MARK) {
        return Ok(false);
    }
    if let Some(hooks) = path.parent() {
        fs::create_dir_all(hooks).map_err(|error| file_failure(hooks, &error))?;
    }
    write_text(&path, &script())?;
    make_executable(&path)?;
    Ok(true)
}

fn make_executable(path: &Path) -> Result<()> {
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .map_err(|error| file_failure(path, &error))
}

/// Return the hook. Git gives it the name of the repository, and a line for each branch
/// that is sent.
fn script() -> String {
    format!(
        r#"#!/bin/sh
{MARK} a board is sent only to the repository that was named for it.
while read -r sent _; do
    case "$sent" in
    refs/heads/{BRANCH}*)
        branch=${{sent#refs/heads/}}
        if [ "$1" != "$(git config "branch.$branch.pushRemote")" ]; then
            echo "$branch is the board of Agent Clockwork and does not go to $1." >&2
            echo "Nothing was sent. To send it there all the same: --no-verify" >&2
            exit 1
        fi ;;
    esac
done
"#
    )
}
