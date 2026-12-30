//! `cwk ipc <command>`: the same commands for an agent.
//!
//! The answers are plain text without frames and colours, one fact to a line, because
//! an agent pays for each character it reads. Commands of the person are refused.

use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use clap::{ArgMatches, Command};
use cwk_application::library::{Library, NoteList};
use cwk_application::overview::Overview;
use cwk_application::prompt_sources::TaskSources;
use cwk_application::proposals as filed;
use cwk_application::resources::ResourceUse;
use cwk_application::task_details::TaskDetails;
use cwk_domain::actor::Actor;
use cwk_domain::archive::BoardFilter;
use cwk_domain::failure::{Failure, Result, fail};
use cwk_domain::names::{ProposalId, RoleName, TaskId, TopicName};
use cwk_presenters::help::CommandHelp;
use cwk_presenters::ipc::{self, BoardParts};
use cwk_presenters::refusal;

use crate::arguments::{self, Arguments};
use crate::prompt_writer::PromptWriter;
use crate::typed::{self, Typed};
use crate::{MISTYPED, READ_ONLY, acting, commands, help, version_line};

const PROGRAM: &str = "cwk ipc";

/// Said after a line that no agent can run. The list of the commands does not say when
/// each is used, and an agent that is sent there does not open the skill.
const WHERE_COMMANDS_ARE: &str =
    "Your commands are in the skills: open the one for what you want to do.";

/// Commands of every agent, in the order in which the help lists them.
const OF_AGENTS: [&str; 16] = [
    "task show",
    "task prompt",
    "task checkpoint",
    "task attach",
    "task ask",
    "task halt",
    "task hand-off",
    "proposal new",
    "proposal list",
    "proposal show",
    "knowledge list",
    "knowledge show",
    "knowledge write",
    "role list",
    "role check",
    "role prompt",
];

/// Commands added for a role that plans. Who may act is decided by the operations.
const OF_PLANNERS: [&str; 15] = [
    "board",
    "task new",
    "task edit",
    "task answer",
    "task accept",
    "task send-back",
    "task lift",
    "task priority",
    "task branch",
    "task abandon",
    "proposal take",
    "proposal reject",
    "resource list",
    "resource declare",
    "resource undeclare",
];

/// Carry out one line of an agent. `line` is without `ipc`.
pub fn run(line: Vec<String>) -> ExitCode {
    let cwk = commands::cwk_for_agents();
    let typed = typed::read(&cwk, PROGRAM, line);
    let answer = match typed {
        Typed::Version => Ok((version_line(), true)),
        Typed::Overview(_, _, options) => {
            own_commands(&cwk, options).map(|text| (text, true))
        }
        Typed::Help(command) => help_of(&cwk, &command).map(|text| (text, true)),
        Typed::Mistyped(because, command) => {
            if let Err(failure) = check_is_for_agents(&command) {
                return refuse(&failure);
            }
            let usage = if command.commands.is_empty() {
                format!("\nusage: {}", ipc::usage(&command))
            } else {
                format!(" {WHERE_COMMANDS_ARE}")
            };
            print_error(&ipc::refusal(&format!("{because}{usage}")));
            return ExitCode::from(MISTYPED);
        }
        Typed::Command(path, matches) => answer(&path.join(" "), matches),
    };
    match answer {
        Ok((text, is_complete)) => {
            // The reader may have left, as `head` does. Then no one reads the fault.
            let _ = writeln!(io::stdout(), "{text}");
            if is_complete { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(failure) => refuse(&failure),
    }
}

fn refuse(failure: &Failure) -> ExitCode {
    print_error(&ipc::refusal(&refusal::for_agent(failure)));
    ExitCode::FAILURE
}

fn print_error(text: &str) {
    // If no one reads it, the exit code still says that it failed.
    let _ = writeln!(io::stderr(), "{text}");
}

/// Print what could not be read, each once.
fn warn_of<'a>(failures: impl IntoIterator<Item = &'a Failure>) {
    for failure in failures {
        print_error(&ipc::warning(&failure.to_string()));
    }
}

/// Return the commands of agents under a subject, or the command itself.
fn commands_under(command: &str) -> impl Iterator<Item = &'static str> {
    let known = OF_AGENTS.into_iter().chain(OF_PLANNERS);
    let beneath = format!("{command} ");
    let command = command.to_string();
    known.filter(move |known| *known == command || known.starts_with(&beneath))
}

fn check_is_for_agents(command: &CommandHelp) -> Result<()> {
    let name = command.name.trim_start_matches(PROGRAM).trim_start();
    if name.is_empty() || commands_under(name).next().is_some() {
        return Ok(());
    }
    fail(format!("`cwk {name}` is for a person. {WHERE_COMMANDS_ARE}"))
}

/// Return the help of one command, as an agent types it.
fn describe(cwk: &Command, name: &str) -> CommandHelp {
    let mut command = cwk;
    for word in name.split(' ') {
        command = command.find_subcommand(word).unwrap_or(command);
    }
    help::of(command, &format!("{PROGRAM} {name}"))
}

/// List the commands of the role that asks. A person is shown all of them.
fn own_commands(cwk: &Command, options: ArgMatches) -> Result<String> {
    let arguments = Arguments::new(options);
    let actor = arguments.actor()?;
    let may_plan = match &actor {
        Actor::Person(_) => true,
        Actor::Agent(role) => {
            let roles = Library { root: &arguments.board }.roles()?;
            roles.get(role).is_some_and(|role| role.plans)
        }
    };
    let planning = OF_PLANNERS.into_iter().filter(|_| may_plan);
    let listed = OF_AGENTS.into_iter().chain(planning);
    let listed: Vec<CommandHelp> = listed.map(|name| describe(cwk, name)).collect();
    Ok(ipc::own_commands(&actor, arguments::own_terminal().as_deref(), &listed))
}

/// Return the help of one command, or list those of a subject.
fn help_of(cwk: &Command, command: &CommandHelp) -> Result<String> {
    check_is_for_agents(command)?;
    if command.commands.is_empty() {
        return Ok(ipc::command(command));
    }
    let subject = command.name.trim_start_matches(PROGRAM).trim_start();
    let (of_agents, of_planners): (Vec<&str>, Vec<&str>) =
        commands_under(subject).partition(|name| OF_AGENTS.contains(name));
    let describe = |names: Vec<&str>| -> Vec<CommandHelp> {
        names.into_iter().map(|name| describe(cwk, name)).collect()
    };
    Ok(ipc::subject(&describe(of_agents), &describe(of_planners)))
}

/// Carry a command out. Return its answer, and whether all of it could be read.
fn answer(command: &str, line: ArgMatches) -> Result<(String, bool)> {
    if commands_under(command).next().is_none() {
        return fail(format!("`cwk {command}` is for a person. {WHERE_COMMANDS_ARE}"));
    }
    let mut arguments = Arguments::new(line);
    arguments.read_piped_text()?;
    if arguments.names_role() && READ_ONLY.contains(&command) {
        return fail(format!(
            "`{PROGRAM} {command}` is the same for everybody, so --as is not accepted."
        ));
    }
    arguments.check_board_path()?;
    let root = arguments.board.as_path();
    if !root.exists() {
        return fail(format!("no board at {}.", root.display()));
    }
    let text = match command {
        "board" => return show_board(root, &arguments.board_filter()?),
        "task show" => return show_task(root, &arguments.task_id()?),
        "task prompt" => {
            let sources = TaskSources::read(root, &arguments.task_id()?)?;
            PromptWriter { root }.task_prompt(&sources)?.text
        }
        "role prompt" => {
            let role = RoleName::new(arguments.needed("id")?)?;
            let role = Library { root }.role(&role)?;
            PromptWriter { root }.role_prompt(&role)?.text
        }
        "proposal list" => ipc::proposals(&filed::all(root)?),
        "proposal show" => {
            let id = ProposalId::new(arguments.needed("id")?)?;
            ipc::proposal(&filed::find(root, &id)?)
        }
        "resource list" => {
            let used = ResourceUse::read(root)?;
            ipc::resources(&used.declared, &used.board, &used.external_usage)
        }
        "role list" => ipc::roles(&Library { root }.roles()?),
        "role check" => {
            let library = Library { root };
            let name = RoleName::new(arguments.needed("id")?)?;
            let warnings = library.check_role(&library.role(&name)?)?;
            ipc::checked_role(&name, &warnings)
        }
        "knowledge list" | "knowledge show" | "knowledge write" => {
            answer_from_notes(command, &arguments)?
        }
        _ => ipc::change(&acting::change_board(command, &arguments)?),
    };
    Ok((text, true))
}

fn show_board(root: &Path, filter: &BoardFilter) -> Result<(String, bool)> {
    let overview = Overview::read(root)?;
    warn_of(overview.failures());
    let archives = overview.archives(filter);
    let hidden = overview.not_shown(filter);
    let running = overview.running.as_ref().ok();
    let empty = Default::default();
    let state = running.unwrap_or(&empty);
    let text = ipc::board(&BoardParts {
        tasks: &overview.tasks,
        in_work: filter.has_work.then_some(&overview.in_work),
        agents: &state.agents,
        calls: running.map(|state| state.calls.as_slice()),
        accepted_later: &overview.accepted_later,
        open_proposals: &overview.open_proposals,
        has_motor: overview.motor.is_some(),
        plan: &state.start_plan,
        blockers: &state.blockers,
        shared_folder: state.shared_folder.as_ref(),
        on_other_branches: &state.on_other_branches,
        without_branch: &state.without_branch,
        worktrees: &state.worktrees,
        accepted_unmerged: &state.accepted_unmerged,
        archives: &archives,
        order: &overview.last_moves.order,
        moments: &overview.last_moves.moments,
        hidden: &hidden,
    });
    Ok((text, overview.failures().is_empty()))
}

fn show_task(root: &Path, id: &TaskId) -> Result<(String, bool)> {
    let details = TaskDetails::read(root, id)?;
    warn_of(&details.errors);
    let evidence = details
        .evidence
        .iter()
        .map(|file| format!("{} ({}): {}", file.name, file.role, file.path.display()));
    // Its own agent knows that it works.
    let is_own = arguments::own_terminal() == Some(id.to_string());
    let text = ipc::task(&ipc::TaskParts {
        task: &details.task,
        board: &details.board,
        readiness: &details.readiness,
        blocker: details.blocker.as_ref(),
        agent: details.agent.as_ref().filter(|_| !is_own),
        resources: &details.resources,
        evidence: &evidence.collect::<Vec<_>>(),
        proposals: &details.proposals,
        report: &details.report,
    });
    Ok((text, details.errors.is_empty()))
}

/// List, print or write notes.
fn answer_from_notes(command: &str, arguments: &Arguments) -> Result<String> {
    let library = Library { root: &arguments.board };
    let actor = arguments.actor()?;
    let named = arguments.named_role()?;
    if command == "knowledge list" {
        return Ok(match library.note_list(&actor, named)? {
            NoteList::OfAllRoles(topics) => ipc::notes(&topics, &[]),
            NoteList::OfRole(role, topics) => {
                ipc::notes(&[(role, topics.topics)].into(), &topics.misnamed)
            }
        });
    }
    let topic = TopicName::new(arguments.needed("id")?)?;
    if command == "knowledge show" {
        return Ok(library.note_for(&actor, named, &topic)?.text);
    }
    let text = arguments.text("text").unwrap_or_default();
    let written = library.write_note(&actor, named, topic.clone(), text)?;
    let how = if written.is_corrected { "replaced" } else { "written" };
    Ok(format!("ok: {topic} is {how} for {}", written.role))
}
