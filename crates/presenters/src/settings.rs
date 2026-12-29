//! The settings that count on a board, with where each was set, and the version of the
//! engine. Used by `cwk settings show` and `cwk --version`.

use cwk_domain::current_setting::{CurrentSetting, SettingSource, SettingsFile};

use crate::block::Block;
use crate::text::Text;
use crate::theme::{self, QUIET, section, table};

/// Render the settings, and the two files beneath them.
pub fn as_table(
    settings: &[CurrentSetting],
    machine_file: &SettingsFile,
    board_file: &SettingsFile,
) -> Block {
    let row = |setting: &CurrentSetting| {
        vec![
            Text::plain(&setting.name),
            value_of(setting),
            match setting.source {
                SettingSource::Default => Text::styled("default", QUIET),
                SettingSource::Machine => Text::plain("this machine"),
                SettingSource::Board => Text::plain("this project"),
            },
        ]
    };
    let rows = settings.iter().map(row).collect();
    let settings = table(&["setting", "value", "set by"], &[], rows);
    Block::Group(vec![
        section("Settings", Block::Table(settings), "cwk settings example"),
        Block::Text(file_line("this project", board_file)),
        Block::Text(file_line("this machine", machine_file)),
    ])
}

fn value_of(setting: &CurrentSetting) -> Text {
    match setting.value.as_deref() {
        None => Text::styled("not set", QUIET),
        Some("") => Text::styled("none", QUIET),
        Some(value) => Text::plain(value),
    }
}

fn file_line(owner: &str, file: &SettingsFile) -> Text {
    let missing = if file.is_there { "" } else { ", which does not exist" };
    theme::note(&format!("{owner}: {}{missing}", file.path.display()))
}

/// Return the version as one line. `commit` is what it was built from, and whether files
/// were changed since.
pub fn version_text(number: &str, commit: Option<&(String, bool)>) -> String {
    match commit {
        None => format!("cwk {number}"),
        Some((commit, false)) => format!("cwk {number} ({commit})"),
        Some((commit, true)) => format!("cwk {number} ({commit} and later changes)"),
    }
}
