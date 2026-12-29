//! The declared commands as plain values for the help. So the module that draws the
//! help needs to know nothing of `clap`.

use clap::{Arg, Command};
use cwk_presenters::help::{CommandHelp, Need, OptionHelp};

use crate::commands::{ALTERNATIVES, BRANCH_OPTIONS};

/// Return the help of a command. `name` is what is typed for it.
pub fn of(command: &Command, name: &str) -> CommandHelp {
    let options = command.get_arguments().filter(|option| !option.is_hide_set());
    let mut options: Vec<&Arg> = options.collect();
    options.sort_by_key(|option| option.get_id() == "as");
    CommandHelp {
        name: name.to_string(),
        summary: summary_of(command),
        options: options.into_iter().map(of_option).collect(),
        commands: command
            .get_subcommands()
            .map(|act| (act.get_name().to_string(), summary_of(act)))
            .collect(),
    }
}

/// Return the help of all subjects.
pub fn of_subjects(cwk: &Command) -> Vec<CommandHelp> {
    let subjects = cwk.get_subcommands();
    subjects
        .map(|subject| of(subject, &format!("cwk {}", subject.get_name())))
        .collect()
}

fn of_option(option: &Arg) -> OptionHelp {
    let names_branch = BRANCH_OPTIONS.iter().any(|name| option.get_id() == *name);
    let need = match (option.is_required_set(), names_branch) {
        (true, _) => Need::Needed,
        (false, true) => Need::OneIsNeeded,
        (false, false) => Need::Optional,
    };
    let name = option.get_long().map(|name| format!("--{name}"));
    let value = match &name {
        None => Some(option.get_id().as_str().to_uppercase()),
        Some(_) if option.get_action().takes_values() => {
            Some(option.get_value_names().unwrap_or_default().join(" "))
        }
        Some(_) => None,
    };
    OptionHelp {
        name,
        value,
        summary: option.get_help().map(ToString::to_string).unwrap_or_default(),
        choices: choices_of(option),
        need,
        is_alternative: ALTERNATIVES.iter().any(|name| option.get_id() == *name),
    }
}

/// Return the values that an option can have, or none if any will do.
pub fn choices_of(option: &Arg) -> Vec<String> {
    if !option.get_action().takes_values() {
        return Vec::new();
    }
    let values = option.get_possible_values();
    values.iter().map(|value| value.get_name().to_string()).collect()
}

fn summary_of(command: &Command) -> String {
    command.get_about().map(ToString::to_string).unwrap_or_default()
}
