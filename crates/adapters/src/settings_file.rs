//! The two TOML files with settings, and how a value is read out of them: one file for
//! all projects of the machine, one for the board.
//!
//! The names of all sections and of the keys in those that are read are checked, so
//! that a misspelt one is not passed over.

use std::env;
use std::path::{Path, PathBuf};

use cwk_domain::failure::{Result, fail};
use cwk_domain::variables;
use toml::{Table, Value};

use crate::environment;
use crate::store::read_text;

pub const FILE_NAME: &str = "settings.toml";

const SECTIONS: [&str; 11] = [
    "default",
    "roles",
    "host",
    "isolation",
    "worktree",
    "motor",
    "notify",
    "git",
    "tasks",
    "machine",
    "resources",
];

/// Sections that hold for all projects, so a board cannot set them.
const MACHINE_SECTIONS: [&str; 2] = ["machine", "resources"];

/// Sections about one project, so the machine cannot set them.
const BOARD_SECTIONS: [&str; 2] = ["git", "tasks"];

pub(crate) fn read_machine() -> Result<Table> {
    let path = machine_folder()?.join(FILE_NAME);
    let settings = read_file(&path)?;
    match BOARD_SECTIONS.iter().find(|name| settings.contains_key(**name)) {
        None => Ok(settings),
        Some(name) => fail(format!(
            "{} has a section [{name}], which is about one project. Put it in the \
             .agent-clockwork/settings.toml of that project.",
            path.display()
        )),
    }
}

pub(crate) fn read_board(root: &Path) -> Result<Table> {
    let path = root.join(FILE_NAME);
    let settings = read_file(&path)?;
    match MACHINE_SECTIONS.iter().find(|name| settings.contains_key(**name)) {
        None => Ok(settings),
        Some(name) => fail(format!(
            "{} has a section [{name}], which all projects share. Put it in {}.",
            path.display(),
            machine_folder()?.join(FILE_NAME).display()
        )),
    }
}

/// Return what a settings file says. One that is not there says nothing.
pub(crate) fn read_file(path: &Path) -> Result<Table> {
    if !path.is_file() {
        return Ok(Table::new());
    }
    let text = read_text(path)?;
    let settings: Table = match toml::from_str(&text) {
        Ok(settings) => settings,
        Err(error) => {
            let before = error.span().and_then(|span| text.get(..span.start));
            let line = before.unwrap_or_default().matches('\n').count() + 1;
            return fail(format!(
                "{}: {} (line {line})",
                path.display(),
                error.message()
            ));
        }
    };
    match settings.keys().find(|name| !SECTIONS.contains(&name.as_str())) {
        None => Ok(settings),
        Some(name) => fail(format!(
            "{} has an unknown section [{name}]. Known: {}.",
            path.display(),
            SECTIONS.join(", ")
        )),
    }
}

/// Return the folder of the machine: `agent-clockwork` where the person has their
/// settings.
pub fn machine_folder() -> Result<PathBuf> {
    if let Some(path) = env::var_os(variables::MACHINE).filter(|path| !path.is_empty())
    {
        let path = PathBuf::from(path);
        if !path.is_absolute() {
            return fail(format!(
                "CWK_MACHINE has to be a full path, not {}",
                path.display()
            ));
        }
        return Ok(path);
    }
    Ok(environment::folder_of_person("XDG_CONFIG_HOME", ".config")?
        .join("agent-clockwork"))
}

/// Return the settings of the machine with those of the board put over them.
pub(crate) fn merged(machine: Table, board: Table) -> Table {
    let mut merged = machine;
    for (key, value) in board {
        let value = match (merged.remove(&key), value) {
            (Some(Value::Table(below)), Value::Table(above)) => {
                Value::Table(self::merged(below, above))
            }
            (_, value) => value,
        };
        merged.insert(key, value);
    }
    merged
}

/// Return what `use` says in a section, the board first.
pub(crate) fn choice(
    machine: &Table,
    board: &Table,
    name: &str,
    keys: &[&str],
) -> Result<Option<String>> {
    for settings in [board, machine] {
        if let Some(section) = table(settings, name, Some(keys))?
            && let Some(word) = text(section, "use", name)?
        {
            return Ok(Some(word.to_string()));
        }
    }
    Ok(None)
}

/// Return a section, which has no other keys than these if they are given.
pub(crate) fn table<'a>(
    settings: &'a Table,
    name: &str,
    keys: Option<&[&str]>,
) -> Result<Option<&'a Table>> {
    settings.get(name).map(|section| as_table(section, name, keys)).transpose()
}

pub(crate) fn as_table<'a>(
    value: &'a Value,
    name: &str,
    keys: Option<&[&str]>,
) -> Result<&'a Table> {
    let Value::Table(section) = value else {
        return fail(format!("`{name}` in settings is a table"));
    };
    let Some(keys) = keys else {
        return Ok(section);
    };
    match section.keys().find(|key| !keys.contains(&key.as_str())) {
        None => Ok(section),
        Some(key) => fail(format!(
            "`{name}` in settings has an unknown key '{key}'. Known: {}.",
            keys.join(", ")
        )),
    }
}

/// Return a text that only the board itself can set.
pub(crate) fn board_text<'a>(
    board: &'a Table,
    section: &str,
    key: &str,
    keys: &[&str],
) -> Result<Option<&'a str>> {
    match table(board, section, Some(keys))? {
        None => Ok(None),
        Some(section_table) => text(section_table, key, section),
    }
}

/// Return a whole number of at least 1.
pub(crate) fn count(section: &Table, key: &str, name: &str) -> Result<Option<u64>> {
    count_of(section, key, name, "")
}

/// Return a whole number of at least 1. `unit` says of what, for a refusal.
pub(crate) fn count_of(
    section: &Table,
    key: &str,
    name: &str,
    unit: &str,
) -> Result<Option<u64>> {
    let Some(value) = section.get(key) else {
        return Ok(None);
    };
    let number = value.as_integer().and_then(|number| u64::try_from(number).ok());
    match number {
        Some(number) if number >= 1 => Ok(Some(number)),
        _ => {
            let typed = match value {
                Value::String(text) => format!("'{text}'"),
                _ => value.to_string(),
            };
            fail(format!(
                "`{name}.{key}` in settings has to be a whole number{unit}, at least 1, \
                 and not {typed}."
            ))
        }
    }
}

pub(crate) fn text<'a>(
    section: &'a Table,
    key: &str,
    name: &str,
) -> Result<Option<&'a str>> {
    match section.get(key) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text)),
        Some(_) => fail(format!("`{name}.{key}` in settings has to be a text")),
    }
}

pub(crate) fn unknown<T>(setting: &str, word: &str, known: &str) -> Result<T> {
    fail(format!(
        "`{setting}` in settings is '{word}', which is not known. Known: {known}."
    ))
}
