//! The options of a command as values of the engine.
//!
//! Also finds out what was not typed: the board, the task and the role, which an agent
//! has in its environment.

use std::io::{self, IsTerminal, Read};
use std::path::PathBuf;
use std::{env, fs};

use clap::ArgMatches;
use cwk_application::actions::TaskDraft;
use cwk_domain::actor::Actor;
use cwk_domain::archive::{ArchiveKind, BoardFilter, DEFAULT_COUNT};
use cwk_domain::contract::{Contract, ContractRef, ProvenanceKind};
use cwk_domain::failure::{Failure, Result, fail};
use cwk_domain::handoff::Handover;
use cwk_domain::names::{BranchName, ContractName, ResourceId, RoleName, TaskId};
use cwk_domain::question::Audience;
use cwk_domain::stage::{Priority, TaskKind};
use cwk_domain::task_change::TaskEdit;
use cwk_domain::variables;

/// Options whose text can be piped in, to spare it the quoting of a shell.
const LONG_TEXTS: [&str; 7] =
    ["report", "despite", "text", "reason", "brief", "why", "message"];

/// The board of the project in this folder.
const BOARD_HERE: &str = ".agent-clockwork";

/// What was typed for one command.
pub struct Arguments {
    pub board: PathBuf,
    /// The role named with `--as`.
    role: Option<String>,
    options: ArgMatches,
    /// The option that was given as `-`, and the text that was piped in for it.
    piped: Option<(&'static str, String)>,
}

impl Arguments {
    /// Take the options of the command out of the whole line.
    pub fn new(line: ArgMatches) -> Arguments {
        let board = text_of(&line, "board").map(PathBuf::from);
        // A new board is made here, also by an agent that works on another one.
        let own = if line.subcommand_name() == Some("init") {
            PathBuf::from(BOARD_HERE)
        } else {
            default_board()
        };
        let role_in_front = text_of(&line, "as");
        let mut options = line;
        while let Some((_, inner)) = options.remove_subcommand() {
            options = inner;
        }
        let role_at_end = text_of(&options, "as");
        Arguments {
            board: board.unwrap_or(own),
            role: role_at_end.or(role_in_front),
            options,
            piped: None,
        }
    }

    /// Read the text of an option that was given as `-` from what is piped in.
    pub fn read_piped_text(&mut self) -> Result<()> {
        let is_piped = |name: &&str| self.text(name) == Some("-");
        let piped: Vec<&'static str> =
            LONG_TEXTS.into_iter().filter(is_piped).collect();
        let name = match piped[..] {
            [] => return Ok(()),
            [name] => name,
            _ => {
                return fail(format!(
                    "{} are both `-`, and only one text can be piped in.",
                    piped.join(" and ")
                ));
            }
        };
        if io::stdin().is_terminal() {
            return fail(format!("{name} is `-`, and nothing is piped in."));
        }
        let mut text = String::new();
        io::stdin()
            .read_to_string(&mut text)
            .map_err(|error| Failure::new(format!("what is piped in: {error}")))?;
        let text = text.trim_end().trim_start_matches('\n').to_string();
        if text.is_empty() {
            return fail(format!("{name} is `-`, and what is piped in is empty."));
        }
        self.piped = Some((name, text));
        Ok(())
    }

    /// Refuse a board whose path is no text: agents are found by it, and those of such
    /// a board could not be told from others.
    pub fn check_board_path(&self) -> Result<()> {
        let path = self.board.canonicalize().unwrap_or_else(|_| self.board.clone());
        if path.to_str().is_some() {
            return Ok(());
        }
        fail(format!(
            "{} has a character in its path that is not UTF-8. Rename that folder.",
            path.display()
        ))
    }

    /// Return whether a role was named with `--as`.
    pub fn names_role(&self) -> bool {
        self.role.is_some()
    }

    /// Return who acts: the role of `--as` or of the environment, or else a person.
    pub fn actor(&self) -> Result<Actor> {
        let own = variable(variables::ROLE);
        let typed = self.role.as_deref().unwrap_or_default().trim();
        if !typed.is_empty() && !own.is_empty() && typed != own {
            return fail(format!(
                "you are {own} here, and --as says {typed}. Leave --as out to act as \
                 {own}."
            ));
        }
        let role = if typed.is_empty() { &own } else { typed };
        if !role.is_empty() {
            return Ok(Actor::Agent(RoleName::new(role)?));
        }
        let name = env::var("USER").ok().filter(|name| !name.is_empty());
        Ok(Actor::Person(name.unwrap_or_else(|| "a person".to_string())))
    }

    /// Return the role that `--role` names, if it was given.
    pub fn named_role(&self) -> Result<Option<RoleName>> {
        self.text("role").map(RoleName::new).transpose()
    }

    /// Return the text of an option, or `None` if it was not given.
    pub fn text(&self, name: &str) -> Option<&str> {
        if let Some((piped, text)) = &self.piped
            && *piped == name
        {
            return Some(text);
        }
        let text = self.options.try_get_one::<String>(name).ok().flatten();
        text.map(String::as_str)
    }

    /// Return the text of an option that the command cannot do without.
    pub fn needed(&self, name: &str) -> Result<&str> {
        self.text(name).ok_or_else(|| Failure::new(format!("--{name} is missing.")))
    }

    /// Return whether an option without a value was given.
    pub fn has(&self, name: &str) -> bool {
        self.options.try_get_one::<bool>(name).ok().flatten() == Some(&true)
    }

    /// Return how many agents a motor may run at once.
    pub fn slots(&self) -> u64 {
        self.options.try_get_one("slots").ok().flatten().copied().unwrap_or(1)
    }

    /// Return the capacity of a resource, if one was given.
    pub fn capacity(&self) -> Option<i64> {
        self.options.try_get_one("capacity").ok().flatten().copied()
    }

    /// Return the task of `--id`, or the one this agent is on.
    pub fn task_id(&self) -> Result<TaskId> {
        match self.task_or_own("id")? {
            Some(id) => Ok(id),
            None => {
                fail("no task was named. Pass --id, or run where CWK_TASK_ID is set.")
            }
        }
    }

    /// Return the task that an option names, or the one this agent is on.
    pub fn task_or_own(&self, name: &str) -> Result<Option<TaskId>> {
        let typed = self.text(name).unwrap_or_default();
        let id = if typed.is_empty() {
            variable(variables::TASK)
        } else {
            typed.to_string()
        };
        if id.is_empty() { Ok(None) } else { TaskId::new(&id).map(Some) }
    }

    /// Return whom `--to` of a question names, or `None` if it was not given.
    pub fn audience(&self) -> Result<Option<Audience>> {
        match self.text("to") {
            None => Ok(None),
            Some("person") => Ok(Some(Audience::Person)),
            Some(role) => Ok(Some(Audience::Role(RoleName::new(role)?))),
        }
    }

    /// Return the decision on a merge, or `None` if none was given.
    pub fn agreed(&self) -> Option<bool> {
        if self.has("yes") {
            Some(true)
        } else if self.has("no") {
            Some(false)
        } else {
            None
        }
    }

    /// Return the bytes of the file to attach, or what is piped in without `--file`.
    pub fn evidence(&self) -> Result<Vec<u8>> {
        let unreadable =
            |name: &str, error: io::Error| Failure::new(format!("{name}: {error}"));
        if let Some(path) = self.text("file") {
            return fs::read(path).map_err(|error| unreadable(path, error));
        }
        if io::stdin().is_terminal() {
            return fail(
                "there is nothing to attach. Name a file with --file, or pipe the \
                 content in.",
            );
        }
        let mut bytes = Vec::new();
        let read = io::stdin().read_to_end(&mut bytes);
        read.map_err(|error| unreadable("what is piped in", error))?;
        Ok(bytes)
    }

    /// Return what is said and given when a task is handed over.
    pub fn handover(&self) -> Result<Handover> {
        let mut deliveries: Vec<(ContractName, String)> = Vec::new();
        for text in self.all("delivers") {
            let Some((name, value)) = text.split_once('=') else {
                return fail(format!("expected name=value, got '{text}'"));
            };
            let name = ContractName::new(name)?;
            // The last one counts where a value is given twice.
            deliveries.retain(|(other, _)| *other != name);
            deliveries.push((name, value.to_string()));
        }
        let text = |name| self.text(name).unwrap_or_default().to_string();
        Ok(Handover {
            report: self.needed("report")?.to_string(),
            despite: text("despite"),
            deliveries,
            made: self.text("how").and_then(ProvenanceKind::from_text),
            source: text("source"),
        })
    }

    /// Return the new task that the options describe.
    pub fn draft(&self) -> Result<TaskDraft> {
        let given = |name| self.text(name).filter(|text| !text.is_empty());
        let kind = given("kind").and_then(TaskKind::from_text);
        let priority = given("priority").and_then(Priority::from_text);
        Ok(TaskDraft {
            role: RoleName::new(self.needed("role")?)?,
            kind: kind.unwrap_or(TaskKind::Task),
            priority: priority.unwrap_or(Priority::Normal),
            branch: given("branch").map(BranchName::new).transpose()?,
            parent: given("parent").map(TaskId::new).transpose()?,
            provides: self.read_each("gives", Contract::from_text)?,
            requires: self.read_each("needs", ContractRef::from_text)?,
            resources: self.read_each("takes", ResourceId::new)?,
        })
    }

    /// Return the change of a task that the options describe.
    pub fn edit(&self) -> Result<TaskEdit> {
        Ok(TaskEdit {
            brief: self.text("brief").map(str::to_string),
            added_needs: self.read_each("needs", ContractRef::from_text)?,
            removed_needs: self.read_each("without", ContractRef::from_text)?,
        })
    }

    /// Return the values of an option that can be repeated.
    pub fn all(&self, name: &str) -> Vec<&str> {
        let values = self.options.try_get_many::<String>(name).ok().flatten();
        values.unwrap_or_default().map(String::as_str).collect()
    }

    /// Read each value of an option that can be repeated.
    fn read_each<T>(&self, name: &str, read: fn(&str) -> Result<T>) -> Result<Vec<T>> {
        self.all(name).into_iter().map(read).collect()
    }

    /// Return what `cwk board` shows: the work, or what is over, or all of it.
    pub fn board_filter(&self) -> Result<BoardFilter> {
        let has_all = self.has("all");
        let is_wanted = |kind: &ArchiveKind| match kind {
            ArchiveKind::Finished => has_all || self.has("finished"),
            ArchiveKind::Abandoned => has_all || self.has("abandoned"),
        };
        let kinds: Vec<ArchiveKind> =
            ArchiveKind::ALL.into_iter().filter(is_wanted).collect();
        let latest = self.options.try_get_one::<u64>("last").ok().flatten();
        if latest.is_some() && kinds.is_empty() {
            return fail(
                "--last limits work that is over. Add --finished, --abandoned or --all.",
            );
        }
        let latest = latest.map(|count| usize::try_from(*count).unwrap_or(usize::MAX));
        Ok(BoardFilter {
            has_work: has_all || kinds.is_empty(),
            kinds,
            latest: latest.unwrap_or(DEFAULT_COUNT),
        })
    }
}

/// Return the text of an option, or `None` if the command has no such option or it was
/// not given.
pub fn text_of(options: &ArgMatches, name: &str) -> Option<String> {
    options.try_get_one::<String>(name).ok().flatten().cloned()
}

/// Return the terminal of the agent that types this: its room or its task.
pub fn own_terminal() -> Option<String> {
    let places = [variable(variables::ROOM), variable(variables::TASK)];
    places.into_iter().find(|place| !place.is_empty())
}

/// Return the board here, or else the one that an agent was given.
fn default_board() -> PathBuf {
    let board = PathBuf::from(BOARD_HERE);
    let own = variable(variables::BOARD);
    if board.exists() || own.is_empty() { board } else { PathBuf::from(own) }
}

/// Return whether an agent was started in this terminal. What is refused there is said
/// with the skill, also after a command for a person.
pub fn is_terminal_of_agent() -> bool {
    !variable(variables::ROLE).is_empty()
}

fn variable(name: &str) -> String {
    env::var(name).unwrap_or_default().trim().to_string()
}
