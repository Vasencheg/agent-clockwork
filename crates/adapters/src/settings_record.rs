//! What `cwk init` writes into the settings of a board: the main branch, and what the
//! IDs of new tasks begin with.
//!
//! All else in the file stays as the person typed it.

use std::path::Path;

use cwk_domain::failure::{Result, fail};
use cwk_domain::names::{BranchName, TaskPrefix};
use toml::{Table, Value};

use crate::settings::{GIT_KEYS, TASKS_KEYS, read_prefix};
use crate::settings_file::{FILE_NAME, board_text, read_board, read_file};
use crate::store::{read_text, write_text};

/// Return whether a board says which branch work starts from.
pub fn has_base(root: &Path) -> Result<bool> {
    Ok(board_text(&read_board(root)?, "git", "base", &GIT_KEYS)?.is_some())
}

/// Return whether a board says what the IDs of its tasks begin with.
pub fn has_prefix(root: &Path) -> Result<bool> {
    let board = read_board(root)?;
    read_prefix(&board)?;
    Ok(board_text(&board, "tasks", "prefix", &TASKS_KEYS)?.is_some())
}

/// Write down which branch work starts from.
pub fn record_base(root: &Path, branch: &BranchName) -> Result<()> {
    let comment = "Work starts from this branch.";
    record(root, "git", "base", &branch.to_string(), comment)
}

/// Write down what the IDs of new tasks begin with.
pub fn record_prefix(root: &Path, prefix: &TaskPrefix) -> Result<()> {
    let comment = "The names of new tasks begin so.";
    record(root, "tasks", "prefix", &prefix.to_string(), comment)
}

/// Set one text in the settings of a board. All else in the file stays as it was typed.
fn record(root: &Path, section: &str, key: &str, text: &str, why: &str) -> Result<()> {
    let path = root.join(FILE_NAME);
    let before = if path.is_file() { read_text(&path)? } else { String::new() };
    let line = format!("{key} = {}", serde_json::Value::from(text));
    let changed = if read_file(&path)?.contains_key(section) {
        with_line(&before, section, key, &line)
    } else {
        let above = before.trim_end();
        let gap = if above.is_empty() { "" } else { "\n\n" };
        format!("{above}{gap}# {why}\n[{section}]\n{line}\n")
    };
    let settings: Table = toml::from_str(&changed).unwrap_or_default();
    let recorded = settings.get(section).and_then(|section| section.get(key));
    if recorded.and_then(Value::as_str) != Some(text) {
        return fail(format!(
            "{} has a `{section}` setting that cannot be changed here. Write {line} in \
             it.",
            path.display()
        ));
    }
    write_text(&path, &changed)
}

/// Return the settings with that line in a section, in the place of the line that sets
/// the same key. They come back unchanged if the section has no line of its own.
fn with_line(settings: &str, section: &str, key: &str, line: &str) -> String {
    let mut lines: Vec<&str> = settings.lines().collect();
    let is_opening = |line: &&str| {
        let inside = line.trim_start().strip_prefix('[');
        inside
            .and_then(|rest| rest.split_once(']'))
            .is_some_and(|header| header.0.trim() == section)
    };
    let Some(opening) = lines.iter().position(is_opening) else {
        return settings.to_string();
    };
    let inside = lines[opening + 1..].iter();
    let inside = inside.take_while(|line| !line.trim_start().starts_with('['));
    let is_key =
        |line: &str| line.split_once('=').is_some_and(|(name, _)| name.trim() == key);
    match inside.enumerate().find(|(_, line)| is_key(line)) {
        Some((place, _)) => lines[opening + 1 + place] = line,
        None => lines.insert(opening + 1, line),
    }
    format!("{}\n", lines.join("\n"))
}
