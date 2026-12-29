//! Keep the files of the engine out of git.
//!
//! Lines are added to a file with ignored paths, under a mark that says why. The lines
//! of others stay as they are.

use std::fs;
use std::path::Path;

use cwk_domain::failure::Result;

use crate::git;
use crate::store::{file_failure, read_text};

/// What each part that the engine adds begins with.
const MARK: &str = "# Agent Clockwork:";

pub const FILE_NAME: &str = ".gitignore";

/// Ignore a file or a folder of the project in this clone only. The `.gitignore` of a
/// project belongs to its people, and a changed one would stop a switch of branches.
pub fn keep_out_of_project(project: &Path, name: &str, why: &str) -> Result<()> {
    let inside = git::line(project, &["rev-parse", "--show-prefix"])?;
    add_lines(&git::exclude_file(project)?, why, &[&format!("/{inside}{name}")])
}

/// Add those of the lines that the file does not have yet.
pub fn add_lines(path: &Path, why: &str, lines: &[&str]) -> Result<()> {
    let before = if path.is_file() { read_text(path)? } else { String::new() };
    let is_missing = |line: &&&str| !before.lines().any(|known| known.trim() == **line);
    let missing: Vec<&str> = lines.iter().filter(is_missing).copied().collect();
    if missing.is_empty() {
        return Ok(());
    }
    let mut text = before;
    if !text.is_empty() {
        text.push_str(if text.ends_with('\n') { "\n" } else { "\n\n" });
    }
    text.push_str(&format!("{MARK} {why}\n{}\n", missing.join("\n")));
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|error| file_failure(folder, &error))?;
    }
    // Written in its place: the file may be a link that the person made.
    fs::write(path, text).map_err(|error| file_failure(path, &error))
}
