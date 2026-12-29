//! Every setting that counts on a board, with its value and the file it was set in, for
//! the person who asks why the engine does what it does.
//!
//! The values come from where the engine itself reads them, so what is shown is what is
//! used. Resources are left out: `cwk resource list` shows them with who holds them.

use std::path::Path;

use cwk_domain::current_setting::{CurrentSetting, SettingSource, SettingsFile};
use cwk_domain::failure::Result;
use toml::{Table, Value};

use crate::folder_settings::FolderSettings;
use crate::machine_settings::machine_slots;
use crate::role_setups::RoleSetups;
use crate::settings::{Settings, interval, notice_command};
use crate::settings_file::{
    FILE_NAME, machine_folder, merged, read_board, read_machine,
};

/// The settings of a board, and the two files they are read from.
pub struct SettingsOverview {
    pub settings: Vec<CurrentSetting>,
    pub machine_file: SettingsFile,
    pub board_file: SettingsFile,
}

impl SettingsOverview {
    /// Read all settings. One that is wrong is refused as anywhere else.
    pub fn read(root: &Path) -> Result<SettingsOverview> {
        let (machine, board) = (read_machine()?, read_board(root)?);
        let mut values = agent_values(root, &merged(machine.clone(), board.clone()))?;
        values.extend(other_values(root)?);
        let as_setting = |(name, value): (String, Option<String>)| CurrentSetting {
            source: source_of(&name, &machine, &board),
            name,
            value,
        };
        Ok(SettingsOverview {
            settings: values.into_iter().map(as_setting).collect(),
            machine_file: file_in(&machine_folder()?),
            board_file: file_in(root),
        })
    }
}

fn file_in(folder: &Path) -> SettingsFile {
    let path = folder.join(FILE_NAME);
    SettingsFile { is_there: path.is_file(), path }
}

/// Return the agent of all roles, and what is set for single ones.
fn agent_values(
    root: &Path,
    settings: &Table,
) -> Result<Vec<(String, Option<String>)>> {
    let setups = RoleSetups::read(root)?;
    let general = setups.of_others();
    let mut values = vec![
        ("default.agent".to_string(), Some(general.provider.as_text().to_string())),
        ("default.model".to_string(), general.model.as_ref().map(ToString::to_string)),
        (
            "default.effort".to_string(),
            general.effort.map(|effort| effort.as_text().to_string()),
        ),
    ];
    let roles = settings.get("roles").and_then(Value::as_table);
    for (role, section) in roles.into_iter().flatten() {
        for (key, value) in section.as_table().into_iter().flatten() {
            let value = value.as_str().map(str::to_string);
            values.push((format!("roles.{role}.{key}"), value));
        }
    }
    Ok(values)
}

/// Return all settings that are not about agents, in the order of the example.
fn other_values(root: &Path) -> Result<Vec<(String, Option<String>)>> {
    let settings = Settings::read(root)?;
    let folders = FolderSettings::read(root)?;
    let isolation =
        if settings.has_folder_for_each_branch { "worktree" } else { "shared" };
    let values = [
        ("host.use", Some(settings.host.as_text().to_string())),
        ("isolation.use", Some(isolation.to_string())),
        ("worktree.place", Some(folders.place.display().to_string())),
        ("worktree.prefix", Some(folders.prefix)),
        ("worktree.max_folders", Some(settings.max_folders()?.to_string())),
        ("worktree.trust", Some(folders.are_trusted.to_string())),
        ("motor.every", Some(interval(root)?.to_string())),
        ("notify.command", Some(notice_command(root)?.join(" "))),
        ("machine.slots", machine_slots()?.map(|slots| slots.to_string())),
        ("git.base", settings.named_base()?.map(ToString::to_string)),
        (
            "git.delete_empty_branches",
            Some(settings.deletes_empty_branches()?.to_string()),
        ),
        ("tasks.prefix", Some(settings.prefix()?.to_string())),
    ];
    let named = values.into_iter().map(|(name, value)| (name.to_string(), value));
    Ok(named.collect())
}

fn source_of(name: &str, machine: &Table, board: &Table) -> SettingSource {
    if is_set(name, board) {
        SettingSource::Board
    } else if is_set(name, machine) {
        SettingSource::Machine
    } else {
        SettingSource::Default
    }
}

/// Return whether a file sets `section.key`, or `roles.<name>.key`.
fn is_set(name: &str, settings: &Table) -> bool {
    let mut parts = name.split('.');
    let section = parts.next().and_then(|section| settings.get(section));
    parts.try_fold(section, |value, key| Some(value?.get(key))).flatten().is_some()
}
