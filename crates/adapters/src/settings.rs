//! The settings of one board: the host, the folders, the main branch, the motor and the
//! notices. Where the machine says something too, the board counts.

use std::path::Path;

use cwk_domain::failure::{Failure, Remedy, Result, fail};
use cwk_domain::names::{BranchName, TaskPrefix};
use toml::{Table, Value};

use crate::folder_settings::{FolderSettings, WORKTREE_KEYS};
use crate::host::{self, Host};
use crate::settings_file::{
    board_text, choice, count, count_of, merged, read_board, read_machine, table,
    unknown,
};

const HOST_KEYS: [&str; 1] = ["use"];
const ISOLATION_KEYS: [&str; 1] = ["use"];

pub(crate) const GIT_KEYS: [&str; 2] = ["base", "delete_empty_branches"];
pub(crate) const TASKS_KEYS: [&str; 1] = ["prefix"];
const MOTOR_KEYS: [&str; 1] = ["every"];
const NOTIFY_KEYS: [&str; 1] = ["command"];

/// How many folders agents may have where nothing else is set.
const DEFAULT_MAX_FOLDERS: u64 = 2;

/// How many seconds a motor waits between two rounds where nothing else is set.
const DEFAULT_INTERVAL: u64 = 5;

/// What shows the person a notice where nothing else is set. The text comes last.
const DEFAULT_NOTICE_COMMAND: [&str; 4] = [
    "notify-send",
    "--app-name=Agent Clockwork",
    "--urgency=critical",
    "Agent Clockwork",
];

/// What the settings say about one board.
#[derive(Debug, Clone)]
pub struct Settings {
    pub host: &'static dyn Host,
    /// Whether each branch is worked on in a folder of its own.
    pub has_folder_for_each_branch: bool,
    /// The branch that work starts from, if the board names one, or why it is wrong.
    base: Result<Option<BranchName>>,
    /// What the IDs of new tasks begin with, or why it is not known.
    prefix: Result<TaskPrefix>,
    /// Whether a branch without commits goes after its work is accepted.
    deletes_empty_branches: Result<bool>,
    /// How many folders agents may have, where each branch has its own.
    max_folders: Result<u64>,
}

impl Settings {
    /// Read the settings of the machine and of the board.
    pub fn read(root: &Path) -> Result<Settings> {
        Settings::from_tables(&read_machine()?, &read_board(root)?)
    }

    fn from_tables(machine: &Table, board: &Table) -> Result<Settings> {
        let host = match choice(machine, board, "host", &HOST_KEYS)? {
            None => host::DEFAULT,
            Some(word) => match host::from_text(&word) {
                Some(host) => host,
                None => {
                    let known = host::ALL.map(Host::as_text).join(", ");
                    return unknown("host.use", &word, &known);
                }
            },
        };
        let isolation = choice(machine, board, "isolation", &ISOLATION_KEYS)?;
        let has_folder_for_each_branch = match isolation {
            None => false,
            Some(word) => match word.as_str() {
                "shared" => false,
                "worktree" => true,
                _ => return unknown("isolation.use", &word, "shared, worktree"),
            },
        };
        Ok(Settings {
            host,
            has_folder_for_each_branch,
            base: read_base(board),
            prefix: read_prefix(board),
            deletes_empty_branches: read_deletes_empty_branches(board),
            max_folders: read_max_folders(machine, board),
        })
    }

    /// Return the branch that work starts from.
    pub fn base(&self) -> Result<&BranchName> {
        self.named_base()?.ok_or_else(|| {
            let because = "this board does not say which branch work starts from.";
            Failure::new(because).with(Remedy::RecordBaseBranch)
        })
    }

    /// Return the same branch, or `None` where the board does not name it.
    pub fn named_base(&self) -> Result<Option<&BranchName>> {
        self.base.as_ref().map(Option::as_ref).map_err(Failure::clone)
    }

    /// Return what the IDs of new tasks begin with.
    pub fn prefix(&self) -> Result<&TaskPrefix> {
        self.prefix.as_ref().map_err(Failure::clone)
    }

    /// Return how many folders agents may have, where each branch has its own.
    pub fn max_folders(&self) -> Result<u64> {
        self.max_folders.clone()
    }

    /// Return whether a branch without commits goes after its work is accepted.
    pub fn deletes_empty_branches(&self) -> Result<bool> {
        self.deletes_empty_branches.clone()
    }
}

/// Return how many folders agents may have. What the board says goes first.
fn read_max_folders(machine: &Table, board: &Table) -> Result<u64> {
    let settings = merged(machine.clone(), board.clone());
    let limit = match table(&settings, "worktree", Some(&WORKTREE_KEYS))? {
        None => None,
        Some(section) => count(section, "max_folders", "worktree")?,
    };
    Ok(limit.unwrap_or(DEFAULT_MAX_FOLDERS))
}

/// Read the settings for a change of the board. Those about folders and branches are
/// refused too if they are wrong: a change can lead to them after it is written.
pub fn read_checked(root: &Path) -> Result<Settings> {
    let machine = read_machine()?;
    let board = read_board(root)?;
    let settings = Settings::from_tables(&machine, &board)?;
    settings.max_folders()?;
    settings.deletes_empty_branches()?;
    FolderSettings::from_table(root, &merged(machine, board))?;
    Ok(settings)
}

fn read_deletes_empty_branches(board: &Table) -> Result<bool> {
    let section = table(board, "git", Some(&GIT_KEYS))?;
    match section.and_then(|section| section.get("delete_empty_branches")) {
        None => Ok(false),
        Some(Value::Boolean(is_wanted)) => Ok(*is_wanted),
        Some(_) => {
            fail("`git.delete_empty_branches` in settings has to be true or false.")
        }
    }
}

/// Return how many seconds a motor waits between two rounds.
pub fn interval(root: &Path) -> Result<u64> {
    let settings = merged(read_machine()?, read_board(root)?);
    let seconds = match table(&settings, "motor", Some(&MOTOR_KEYS))? {
        None => None,
        Some(section) => count_of(section, "every", "motor", " of seconds")?,
    };
    Ok(seconds.unwrap_or(DEFAULT_INTERVAL))
}

/// Return the command that shows the person a notice. An empty one shows none.
pub fn notice_command(root: &Path) -> Result<Vec<String>> {
    let settings = merged(read_machine()?, read_board(root)?);
    let section = table(&settings, "notify", Some(&NOTIFY_KEYS))?;
    let Some(command) = section.and_then(|section| section.get("command")) else {
        return Ok(default_notice_command());
    };
    let word = |value: &Value| {
        value.as_str().filter(|word| !word.is_empty()).map(ToString::to_string)
    };
    let words = command.as_array().and_then(|words| words.iter().map(word).collect());
    words.ok_or_else(|| {
        Failure::new(
            "`notify.command` has to be a list with the program and its arguments: \
             [\"notify-send\", \"Agent Clockwork\"]. An empty list turns \
             notifications off.",
        )
    })
}

/// Return the command that shows a notice where nothing is set.
pub fn default_notice_command() -> Vec<String> {
    DEFAULT_NOTICE_COMMAND.map(ToString::to_string).to_vec()
}

fn read_base(board: &Table) -> Result<Option<BranchName>> {
    let name = board_text(board, "git", "base", &GIT_KEYS)?;
    let base = name.map(BranchName::new).transpose();
    base.map_err(|failure| Failure::new(format!("`git.base` in settings: {failure}")))
}

pub(crate) fn read_prefix(board: &Table) -> Result<TaskPrefix> {
    match board_text(board, "tasks", "prefix", &TASKS_KEYS)? {
        None => Ok(TaskPrefix::default()),
        Some(prefix) => TaskPrefix::new(prefix).map_err(|failure| {
            Failure::new(format!("`tasks.prefix` in settings: {failure}"))
        }),
    }
}
