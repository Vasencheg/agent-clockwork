//! The help: all commands, the commands of a subject, or one command with its options.
//!
//! The commands are declared in the `cli` crate, which hands them over as plain values.

use crate::block::Block;
use crate::table::Table;
use crate::text::Text;
use crate::theme::{ACTIVE, QUIET, WAITS, note, section, table};

/// Whether a command can do without an option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Need {
    Needed,
    /// One of the options marked so is needed: they say the same.
    OneIsNeeded,
    Optional,
}

/// What a command takes: an option with its value, or a text without a name.
#[derive(Debug, Clone)]
pub struct OptionHelp {
    /// Its name, as in `--reason`, or `None` for a text without one.
    pub name: Option<String>,
    /// What stands for its value, as in `REASON`. A switch has none.
    pub value: Option<String>,
    pub summary: String,
    /// The values it can have, or none if any will do.
    pub choices: Vec<String>,
    pub need: Need,
    /// Whether it cannot be given together with the option before it.
    pub is_alternative: bool,
}

impl OptionHelp {
    /// Return the option as it is typed: `--reason REASON`, or `TITLE` for one without
    /// a name.
    pub fn typed_form(&self) -> String {
        let words = [self.name.as_deref(), self.value.as_deref()];
        words.into_iter().flatten().collect::<Vec<_>>().join(" ")
    }

    /// Return what it is for, and which values it can have.
    pub fn explanation(&self) -> String {
        if self.choices.is_empty() {
            return self.summary.clone();
        }
        format!("{}; one of: {}", self.summary, self.choices.join(", "))
    }
}

/// One command, or a subject with its commands.
#[derive(Debug, Clone)]
pub struct CommandHelp {
    /// What is typed for it: `cwk task new`.
    pub name: String,
    pub summary: String,
    pub options: Vec<OptionHelp>,
    /// The commands of a subject with their summaries.
    pub commands: Vec<(String, String)>,
}

impl CommandHelp {
    /// Return the command with what it cannot do without.
    fn usage(&self) -> String {
        if !self.commands.is_empty() {
            return format!("{} <command>", self.name);
        }
        let with = |need| -> Vec<String> {
            let options = self.options.iter().filter(|option| option.need == need);
            options.map(OptionHelp::typed_form).collect()
        };
        let mut words = vec![self.name.clone()];
        words.extend(with(Need::Needed));
        let either = with(Need::OneIsNeeded);
        if !either.is_empty() {
            words.push(format!("({})", either.join(" | ")));
        }
        if !with(Need::Optional).is_empty() {
            words.push("[options]".to_string());
        }
        words.join(" ")
    }
}

/// Frame all subjects with their commands. `cwk` is the program as a subject.
pub fn as_overview(cwk: &CommandHelp, subjects: &[CommandHelp]) -> Block {
    let mut rows = Vec::new();
    for subject in subjects {
        let mut summary = Text::plain(&subject.summary);
        if !subject.commands.is_empty() {
            let commands: Vec<&str> =
                subject.commands.iter().map(|(name, _)| name.as_str()).collect();
            summary =
                summary.and(Text::styled(format!("\n{}", commands.join("  ")), QUIET));
        }
        let name = subject.name.trim_start_matches("cwk ");
        rows.push(vec![Text::plain(name), summary]);
    }
    let usage = Text::styled(
        "cwk [--board PATH] [--as ROLE] <command>, or cwk --version",
        ACTIVE,
    );
    let parts = vec![
        Block::Text(Text::plain(&cwk.summary)),
        empty(),
        Block::Text(usage),
        empty(),
        without_headings(table(&["command", "what it does"], &[], rows)),
    ];
    section("cwk", Block::Group(parts), "cwk <command> --help")
}

/// Frame one command with its options, or a subject with its commands.
pub fn as_command(command: &CommandHelp) -> Block {
    let mut parts = vec![
        Block::Text(Text::plain(&command.summary)),
        empty(),
        Block::Text(Text::styled(command.usage(), ACTIVE)),
    ];
    let mut options: Vec<&OptionHelp> = command.options.iter().collect();
    options.sort_by_key(|option| option.need);
    let has_choice = options.iter().any(|option| option.need == Need::OneIsNeeded);
    if !command.commands.is_empty() {
        let row = |(name, summary): &(String, String)| {
            vec![Text::plain(name), Text::plain(summary)]
        };
        let rows = command.commands.iter().map(row).collect();
        parts.extend([
            empty(),
            without_headings(table(&["name", "summary"], &[], rows)),
        ]);
    } else if !options.is_empty() {
        let row = |option: &OptionHelp| {
            let mark = match option.need {
                Need::Needed => "needed",
                Need::OneIsNeeded => "needed*",
                Need::Optional => "",
            };
            let name = Text::plain(option.typed_form());
            vec![name, Text::styled(mark, WAITS), Text::plain(option.explanation())]
        };
        let rows = options.into_iter().map(row).collect();
        let table = table(&["name", "needed", "summary"], &[], rows);
        parts.extend([empty(), without_headings(table)]);
    }
    if has_choice {
        parts.push(Block::Text(Text::styled("* one of these", QUIET)));
    }
    let hint = if command.commands.is_empty() {
        "".to_string()
    } else {
        format!("{} --help", command.usage())
    };
    section(&command.name, Block::Group(parts), &hint)
}

/// Return how to type the command, for beneath a refusal.
pub fn as_usage(command: &CommandHelp) -> Text {
    note(&format!("{}    all of it: {} --help", command.usage(), command.name))
}

fn empty() -> Block {
    Block::Text(Text::default())
}

fn without_headings(table: Table) -> Block {
    Block::Table(Table { heading_style: None, ..table })
}
