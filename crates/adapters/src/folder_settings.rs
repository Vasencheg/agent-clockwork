//! Where the engine makes folders for agents, and what they are called.
//!
//! Without settings they are in `.agent-clockwork/trees`, named after the project.

use std::path::{Path, PathBuf};

use cwk_domain::failure::{Result, fail};
use toml::{Table, Value};

use crate::environment;
use crate::settings_file::{merged, read_board, read_machine, table, text};
use crate::store::{file_failure, without_dots};

/// Where the folders are, seen from the board.
pub(crate) const DEFAULT_PLACE: &str = "trees";

pub(crate) const WORKTREE_KEYS: [&str; 4] = ["place", "prefix", "max_folders", "trust"];

/// Where the engine makes folders for agents, and what they are called.
#[derive(Debug, Clone)]
pub struct FolderSettings {
    pub place: PathBuf,
    /// What their names begin with: `door_cwk` for the project `door`.
    pub prefix: String,
    /// Whether agents are told not to ask about a folder that the engine made.
    pub are_trusted: bool,
}

impl FolderSettings {
    /// Read them from the settings of the machine and of the board.
    pub fn read(root: &Path) -> Result<FolderSettings> {
        FolderSettings::from_table(root, &merged(read_machine()?, read_board(root)?))
    }

    /// Read them from both settings together.
    pub(crate) fn from_table(root: &Path, settings: &Table) -> Result<FolderSettings> {
        let board = root.canonicalize().map_err(|error| file_failure(root, &error))?;
        let project = board.parent().unwrap_or(&board);
        let project_name = project.file_name().unwrap_or_default().display();
        let mut folders = FolderSettings {
            place: board.join(DEFAULT_PLACE),
            prefix: format!("{project_name}_cwk"),
            are_trusted: false,
        };
        let Some(section) = table(settings, "worktree", Some(&WORKTREE_KEYS))? else {
            return Ok(folders);
        };
        if let Some(place) = text(section, "place", "worktree")? {
            let place = place.trim();
            if place.is_empty() {
                return fail("`worktree.place` in settings names no folder.");
            }
            // A relative path begins at the project.
            folders.place = without_dots(&project.join(with_home(place)?));
        }
        if let Some(prefix) = text(section, "prefix", "worktree")? {
            if !can_begin_folder_name(prefix) {
                return fail(format!(
                    "`worktree.prefix` in settings is '{prefix}', which cannot name a \
                     folder. Use letters, digits and `_`, and after the first of them \
                     also `-` and `.`."
                ));
            }
            folders.prefix = prefix.to_string();
        }
        folders.are_trusted = match section.get("trust") {
            None => false,
            Some(Value::Boolean(are_trusted)) => *are_trusted,
            Some(_) => {
                return fail("`worktree.trust` in settings has to be true or false.");
            }
        };
        Ok(folders)
    }
}

/// Return a path with the home of the person in the place of `~`.
fn with_home(path: &str) -> Result<PathBuf> {
    match path.strip_prefix('~') {
        None => Ok(PathBuf::from(path)),
        Some("") => environment::home(),
        Some(rest) if rest.starts_with('/') => {
            Ok(environment::home()?.join(rest.trim_start_matches('/')))
        }
        Some(_) => fail(format!(
            "`worktree.place` in settings is '{path}', the home of another person. \
             Write the whole path."
        )),
    }
}

fn can_begin_folder_name(prefix: &str) -> bool {
    let is_of_word = |character: char| character.is_alphanumeric() || character == '_';
    prefix.starts_with(is_of_word)
        && prefix
            .chars()
            .all(|character| is_of_word(character) || "-.".contains(character))
}
