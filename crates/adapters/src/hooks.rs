//! Write the hooks of a board into the settings of each agent program, so that the
//! program calls the engine back.
//!
//! Each hook carries a mark with its board. All other settings stay as they are, and a
//! file that is not as expected is left alone.

use std::fs;
use std::path::Path;

use cwk_domain::conversation::Provider;
use cwk_domain::failure::{Result, fail};
use serde_json::{Map, Value, json};

use crate::fenced::indented;
use crate::hook_format::{HookEvent, HookFormat, without_ours};
use crate::ignored;
use crate::providers::adapter_of;
use crate::store::{file_failure, read_text};

/// The key in a hook that says it is of this engine. Its value is the board.
const MARK: &str = "_cwkHook";

/// How many seconds a program waits for an answer.
const TIMEOUT: u64 = 10;

/// Write the hooks for the agents that work in a folder. Return why they were not
/// written for some of the programs.
pub fn install(root: &Path, folder: &Path) -> Result<Vec<(Provider, String)>> {
    let board = root.canonicalize().map_err(|error| file_failure(root, &error))?;
    let board = board.display().to_string();
    let mut failures = Vec::new();
    for provider in Provider::ALL {
        let writer = HookWriter { folder, provider, board: &board };
        if let Err(failure) = adapter_of(provider).install_hooks(&writer) {
            failures.push((provider, failure.because));
        }
    }
    Ok(failures)
}

/// Writes the hooks for one program into its file in a folder.
pub struct HookWriter<'a> {
    folder: &'a Path,
    provider: Provider,
    /// The whole path of the board.
    board: &'a str,
}

impl HookWriter<'_> {
    /// Write them as that format says.
    pub(crate) fn write(&self, format: &HookFormat) -> Result<()> {
        let written = self.put_hooks(format);
        // It has the full path of the board in it, so it is not for others.
        let why = "how a harness calls back here. It names this machine.";
        written
            .and(ignored::keep_out_of_project(self.folder, format.file, why).map(drop))
    }

    fn put_hooks(&self, format: &HookFormat) -> Result<()> {
        let HookWriter { folder, provider, board } = *self;
        let path = folder.join(format.file);
        let mut settings = read_settings(&path)?;
        let mut has_changed = false;
        for event in HookEvent::ALL {
            let hook = json!({
                "type": "command",
                "command": format!(
                    "cwk {} {} --agent {}",
                    board_arguments(board), event.as_text(), provider.as_text()
                ),
                "timeout": TIMEOUT,
                MARK: board,
            });
            let entry = format.entry(event, hook);
            has_changed |=
                put_entry(&mut settings, &path, format.section, event, entry, board)?;
        }
        if !has_changed {
            return Ok(());
        }
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(|error| file_failure(folder, &error))?;
        }
        // Written in its place: the file may be a link that the person made.
        fs::write(&path, format!("{}\n", indented(settings)))
            .map_err(|error| file_failure(&path, &error))
    }
}

/// Put an entry in the place of ours. Return whether the settings are different now.
fn put_entry(
    settings: &mut Map<String, Value>,
    path: &Path,
    section: &str,
    event: HookEvent,
    entry: Value,
    board: &str,
) -> Result<bool> {
    let unexpected = |part: &str| {
        let name = path.file_name().unwrap_or_default().display();
        fail(format!(
            "{part} in {name} has an unexpected format, so the hooks were not written."
        ))
    };
    let events = settings.entry(section).or_insert_with(|| json!({}));
    let Some(events) = events.as_object_mut() else {
        return unexpected(section);
    };
    let entries = events.entry(event.key()).or_insert_with(|| json!([]));
    let Some(entries) = entries.as_array_mut() else {
        return unexpected(&format!("{section}.{}", event.key()));
    };
    let is_ours = |hook: &Value| {
        let command = hook["command"].as_str().unwrap_or_default();
        // One of an older version has no mark.
        hook[MARK] == board || command.contains(&board_arguments(board))
    };
    let mut updated: Vec<Value> =
        entries.iter().filter_map(|entry| without_ours(entry, is_ours)).collect();
    updated.push(entry);
    let has_changed = updated != *entries;
    *entries = updated;
    Ok(has_changed)
}

/// Return the words that are the same in each hook of a board.
fn board_arguments(board: &str) -> String {
    format!("--board {} hook", quoted(board))
}

/// Return a text as one word for a shell.
fn quoted(text: &str) -> String {
    let is_plain = |character: char| {
        character.is_ascii_alphanumeric() || "@%+=:,./-_".contains(character)
    };
    if !text.is_empty() && text.chars().all(is_plain) {
        return text.to_string();
    }
    format!("'{}'", text.replace('\'', "'\"'\"'"))
}

/// Return the settings of a program, or none where it has no file.
fn read_settings(path: &Path) -> Result<Map<String, Value>> {
    if !path.is_file() {
        return Ok(Map::new());
    }
    let text = read_text(path)?;
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    let path = path.display();
    match serde_json::from_str(&text) {
        Ok(Value::Object(settings)) => Ok(settings),
        Ok(_) => {
            fail(format!("{path} is not an object, so nothing was written to it."))
        }
        Err(error) => fail(format!("{path} cannot be read: {error}")),
    }
}
