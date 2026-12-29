//! One setting as a person looks it up: its name, the value that counts and where that
//! was set. What a setting means is known only where it is read, in the adapters.

use std::path::PathBuf;

/// One of the two files that settings are read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsFile {
    pub path: PathBuf,
    /// Both may be missing: then the defaults count.
    pub is_there: bool,
}

/// Where a value was set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingSource {
    /// In no file, so the engine decides.
    Default,
    /// In the file for all projects of this machine.
    Machine,
    /// In the file of this project, which goes first.
    Board,
}

/// A setting and the value that counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentSetting {
    /// Its section and key, as in `motor.every`.
    pub name: String,
    /// `None` where nothing is set and there is no default.
    pub value: Option<String>,
    pub source: SettingSource,
}
