//! Read the line that was typed, and say what is wrong with one that is not understood.
//! What the options mean is in `arguments.rs`.

use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{Arg, ArgMatches, Command, Error};
use cwk_presenters::help::CommandHelp;

use crate::arguments::text_of;
use crate::help;

/// How alike two words are, from 0 to 1, for one to be offered for the other.
const LEAST_SIMILARITY: f64 = 0.7;

/// What the line asks for.
pub enum Typed {
    /// A command, by the words that name it, with its options.
    Command(Vec<String>, ArgMatches),
    /// The version of the engine.
    Version,
    /// The help of all commands, with the options that were typed.
    Overview(CommandHelp, Vec<CommandHelp>, ArgMatches),
    /// The help of one command.
    Help(CommandHelp),
    /// What is wrong with the line, and the command that was meant.
    Mistyped(String, CommandHelp),
}

/// Return the line without `ipc` if it is one of an agent: `ipc` is its first command.
pub fn line_of_agent(words: &[String]) -> Option<Vec<String>> {
    let mut place = 0;
    while words.get(place)?.starts_with('-') {
        let has_value = ["--board", "--as"].contains(&words[place].as_str());
        place += if has_value { 2 } else { 1 };
    }
    (words[place] == "ipc").then(|| [&words[..place], &words[place + 1..]].concat())
}

/// Read the words after `program`: `cwk`, or `cwk ipc`. `cwk` has all its commands.
pub fn read(cwk: &Command, program: &str, words: Vec<String>) -> Typed {
    let words = with_values_joined(words);
    let (command, path) = command_in(cwk, &words);
    let name = format!("{program} {}", path.join(" "));
    let command_help = help::of(command, name.trim_end());
    let wants_overview = path.is_empty();
    match cwk.clone().no_binary_name(true).try_get_matches_from(&words) {
        Ok(matches) if matches.get_flag("version") => Typed::Version,
        Ok(matches) if wants_overview => {
            Typed::Overview(command_help, help::of_subjects(cwk), matches)
        }
        Ok(_) if !command_help.commands.is_empty() => Typed::Help(command_help),
        Ok(matches) => match two_roles(&matches) {
            Some(because) => Typed::Mistyped(because, command_help),
            None => Typed::Command(path, matches),
        },
        Err(error) if error.kind() == ErrorKind::DisplayHelp => {
            if wants_overview {
                let subjects = help::of_subjects(cwk);
                Typed::Overview(command_help, subjects, ArgMatches::default())
            } else {
                Typed::Help(command_help)
            }
        }
        Err(error) => Typed::Mistyped(
            explain(&error, command, &command_help, &words),
            command_help,
        ),
    }
}

/// Return what is wrong if `--as` names one role in front and another at the end.
fn two_roles(line: &ArgMatches) -> Option<String> {
    let front = text_of(line, "as")?;
    let mut options = line;
    while let Some((_, inner)) = options.subcommand() {
        options = inner;
    }
    let end = text_of(options, "as")?;
    (front != end).then(|| {
        format!("--as names {front} in front and {end} at the end. Give it once.")
    })
}

/// Mark each text like `- first point` as a value, or it is taken for an option.
///
/// After an option it is joined to it. Without one it goes to the end, behind `--`.
fn with_values_joined(words: Vec<String>) -> Vec<String> {
    let mut joined: Vec<String> = Vec::new();
    let mut texts = Vec::new();
    let mut words = words.into_iter();
    for word in words.by_ref().take_while(|word| word != "--") {
        let is_text = word.starts_with('-') && word.contains(char::is_whitespace);
        match joined.last_mut() {
            Some(option) if is_text && option.starts_with("--") => {
                option.push('=');
                option.push_str(&word);
            }
            _ if is_text => texts.push(word),
            _ => joined.push(word),
        }
    }
    texts.extend(words);
    if !texts.is_empty() {
        joined.push("--".to_string());
        joined.append(&mut texts);
    }
    joined
}

/// Return the command that a line is about, as far as its words name one.
fn command_in<'a>(cwk: &'a Command, words: &[String]) -> (&'a Command, Vec<String>) {
    let mut command = cwk;
    let mut path = Vec::new();
    let mut words = words.iter();
    while let Some(word) = words.next() {
        if word == "--board" || word == "--as" {
            words.next();
        } else if !word.starts_with('-') {
            let Some(next) = command.find_subcommand(word) else {
                break;
            };
            command = next;
            path.push(word.clone());
        }
    }
    (command, path)
}

/// Return what is wrong with the line, and the nearest that would be right.
fn explain(
    error: &Error,
    command: &Command,
    command_help: &CommandHelp,
    words: &[String],
) -> String {
    let name = &command_help.name;
    let option = option_text(error);
    let value = context(error, ContextKind::InvalidValue);
    match error.kind() {
        ErrorKind::InvalidSubcommand => {
            let word = context(error, ContextKind::InvalidSubcommand);
            unknown_command(&word, command, name)
        }
        // A word where a command is expected.
        ErrorKind::UnknownArgument
            if command.has_subcommands() && !option.starts_with('-') =>
        {
            unknown_command(&option, command, name)
        }
        ErrorKind::UnknownArgument => {
            let options = command.get_arguments().filter_map(Arg::get_long);
            let options: Vec<String> =
                options.map(|option| format!("--{option}")).collect();
            if options.contains(&option) {
                return format!("{option} goes after the command: `{name} {option}`.");
            }
            let from = words.iter().position(|word| word.starts_with(&option));
            let after = &words[from.map_or(words.len(), |place| place + 1)..];
            let values = after.iter().take_while(|word| !word.starts_with('-'));
            let unknown: Vec<&str> = [option.as_str()]
                .into_iter()
                .chain(values.map(String::as_str))
                .collect();
            let near = nearest(&option, &options);
            format!(
                "`{name}` does not take {}.{}",
                unknown.join(" "),
                near.map(|option| format!(" Did you mean `{option}`?"))
                    .unwrap_or_default()
            )
        }
        ErrorKind::MissingRequiredArgument => {
            let missing = missing_options(error, command);
            let verb = if missing.len() > 1 { "are" } else { "is" };
            format!("{} {verb} missing.", missing.join(", "))
        }
        // An option without its value is reported as an empty one.
        ErrorKind::InvalidValue if value.is_empty() => {
            format!("{option} needs a value.")
        }
        ErrorKind::InvalidValue => {
            let named = |arg: &&Arg| arg.get_long() == option.strip_prefix("--");
            let known = command.get_arguments().find(named).map(help::choices_of);
            let known = known.unwrap_or_default().join(", ");
            format!("{option} cannot be '{value}'. It is one of: {known}.")
        }
        ErrorKind::ValueValidation if option == "--capacity" => {
            format!("{option} has to be a whole number, and not '{value}'.")
        }
        ErrorKind::ValueValidation => {
            format!("{option} has to be a whole number, at least 1, and not '{value}'.")
        }
        ErrorKind::ArgumentConflict => {
            let other = context(error, ContextKind::PriorArg);
            let other = other.split(' ').next().unwrap_or_default();
            format!("{option} and {other} cannot be given together.")
        }
        _ => format!("this line is not understood: {}", error.kind()),
    }
}

fn unknown_command(word: &str, command: &Command, name: &str) -> String {
    let known: Vec<String> = command
        .get_subcommands()
        .map(|command| command.get_name().to_string())
        .collect();
    let near = nearest(word, &known);
    format!(
        "there is no command `{name} {word}`.{}",
        near.map(|command| format!(" Did you mean `{name} {command}`?"))
            .unwrap_or_default()
    )
}

fn nearest<'a>(word: &str, known: &'a [String]) -> Option<&'a String> {
    let alike = |other: &String| strsim::normalized_damerau_levenshtein(word, other);
    known
        .iter()
        .filter(|other| alike(other) >= LEAST_SIMILARITY)
        .max_by(|first, second| alike(first).total_cmp(&alike(second)))
}

/// Return the option that the error is about, without its value.
fn option_text(error: &Error) -> String {
    let option = context(error, ContextKind::InvalidArg);
    option.split([' ', '=']).next().unwrap_or_default().to_string()
}

/// Return the missing options in the order in which the help has them.
fn missing_options(error: &Error, command: &Command) -> Vec<String> {
    let Some(ContextValue::Strings(missing)) = error.get(ContextKind::InvalidArg)
    else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for option in command.get_arguments() {
        let id = option.get_id().as_str();
        let (typed, name) = match option.get_long() {
            Some(long) => (format!("--{long} "), format!("--{long}")),
            None => (format!("<{id}>"), id.to_string()),
        };
        if missing.iter().any(|option| option.starts_with(&typed)) {
            names.push(name);
        }
    }
    names
}

fn context(error: &Error, kind: ContextKind) -> String {
    match error.get(kind) {
        Some(ContextValue::String(text)) => text.clone(),
        Some(ContextValue::Strings(texts)) => texts.join(", "),
        _ => String::new(),
    }
}
