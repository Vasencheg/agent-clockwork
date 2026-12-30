//! `cwk`: the start of every command.
//!
//! Reads the line, carries the command out and prints what came of it.

mod acting;
mod answering;
mod arguments;
mod commands;
mod console;
mod editor;
mod help;
mod hook;
mod interrupt;
mod ipc;
mod knowledge;
mod motor;
mod prompt_writer;
mod roles;
mod room;
mod screen;
mod show;
mod typed;

use std::env;
use std::path::Path;
use std::process::ExitCode;

use clap::ArgMatches;
use cwk_application::agent_programs::AgentPrograms;
use cwk_application::library;
use cwk_application::motor::running;
use cwk_application::new_board::{self, StartedBoard};
use cwk_application::prompt_sources::TaskSources;
use cwk_application::proposals as filed;
use cwk_application::resources::{self, ResourceUse};
use cwk_application::start_queue::QueuePreview;
use cwk_domain::failure::{Failure, Result, fail};
use cwk_domain::names::{ProposalId, ResourceId, TaskPrefix};
use cwk_presenters::help as help_view;
use cwk_presenters::motor as motor_view;
use cwk_presenters::resources as resource_view;
use cwk_presenters::settings as settings_view;
use cwk_presenters::text::Text;
use cwk_presenters::{agent, change, proposals, refusal, theme};

use arguments::Arguments;
use console::Console;
use prompt_writer::PromptWriter;
use typed::Typed;

/// The exit code for a line that is not understood.
pub const MISTYPED: u8 = 2;

/// Commands that print the same for every role.
pub const READ_ONLY: [&str; 16] = [
    "init",
    "board",
    "task show",
    "task diff",
    "task prompt",
    "proposal list",
    "proposal show",
    "resource list",
    "motor next",
    "motor status",
    "role list",
    "role check",
    "role prompt",
    "agent list",
    "settings example",
    "settings show",
];

fn main() -> ExitCode {
    let console = Console::new();
    let words: Vec<String> = env::args().skip(1).collect();
    if let Some(line) = typed::line_of_agent(&words) {
        return ipc::run(line);
    }
    match typed::read(&commands::cwk(), "cwk", words) {
        Typed::Version => {
            console.print_line(Text::plain(version_line()));
            ExitCode::SUCCESS
        }
        Typed::Overview(cwk, subjects, _) => {
            console.print(&help_view::as_overview(&cwk, &subjects));
            ExitCode::SUCCESS
        }
        Typed::Help(command) => {
            console.print(&help_view::as_command(&command));
            ExitCode::SUCCESS
        }
        Typed::Mistyped(because, command) => {
            console.refuse(&Failure::new(because));
            console.print_aside(if arguments::is_terminal_of_agent() {
                theme::note(refusal::WHERE_COMMANDS_ARE)
            } else {
                help_view::as_usage(&command)
            });
            ExitCode::from(MISTYPED)
        }
        Typed::Command(path, line) => match run(&console, &path.join(" "), line) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::FAILURE,
            Err(failure) => {
                console.refuse(&failure);
                ExitCode::FAILURE
            }
        },
    }
}

/// Return the version of the engine as it is printed.
pub fn version_line() -> String {
    let (number, commit) = library::version();
    settings_view::version_text(number, commit.as_ref())
}

/// Carry a command out. Return whether all that it shows could be read.
fn run(console: &Console, command: &str, line: ArgMatches) -> Result<bool> {
    let mut arguments = Arguments::new(line);
    arguments.read_piped_text()?;
    if arguments.names_role() && READ_ONLY.contains(&command) {
        return fail(format!(
            "`cwk {command}` is the same for everybody, so --as is not accepted."
        ));
    }
    arguments.check_board_path()?;
    let root = arguments.board.as_path();
    match command {
        "init" => return start_board(console, root, &arguments),
        "settings example" => {
            console.print_raw(library::settings_example()?);
            return Ok(true);
        }
        _ => {}
    }
    if !root.exists() {
        return fail(format!(
            "no board at {}. Start one with `cwk init`.",
            root.display()
        ));
    }
    match command {
        "board" if arguments.has("watch") => {
            show::watch_board(console, root, &arguments.board_filter()?)
        }
        "board" => show::show_board(console, root, &arguments.board_filter()?),
        "task show" => show::show_task(console, root, &arguments.task_id()?),
        "task diff" => {
            let only_names = arguments.has("files");
            show::show_changes(console, root, &arguments.task_id()?, only_names)
        }
        "settings show" => {
            let shown = library::settings(root)?;
            console.print(&settings_view::as_table(
                &shown.settings,
                &shown.machine_file,
                &shown.board_file,
            ));
            Ok(true)
        }
        "answer" => answering::answer(console, &arguments),
        "room" => room::open(console, &arguments),
        "task prompt" => {
            unpack(console)?;
            let id = arguments.task_id()?;
            let sources = TaskSources::read(root, &id)?;
            let prompt = PromptWriter { root }.task_prompt(&sources)?;
            let title = format!("Prompt for {id}");
            roles::print_prompt(console, &title, &prompt, &arguments);
            Ok(true)
        }
        "task start" => start_task(console, &arguments),
        "proposal list" => {
            console.print(&proposals::as_list(&filed::all(root)?));
            Ok(true)
        }
        "proposal show" => {
            let id = ProposalId::new(arguments.needed("id")?)?;
            console.print(&proposals::as_panel(&filed::find(root, &id)?));
            Ok(true)
        }
        "agent list" => {
            let programs = AgentPrograms::read(root)?;
            console.print(&agent::as_table(
                &programs.programs,
                &programs.setups,
                programs.host.as_text(),
                programs.has_host,
            ));
            Ok(true)
        }
        "role list" | "role check" | "role install" | "role prompt" => {
            roles::run(console, command, &arguments).map(|()| true)
        }
        "knowledge list" | "knowledge show" | "knowledge write" => {
            knowledge::run(console, command, &arguments).map(|()| true)
        }
        "resource list" => {
            let used = ResourceUse::read(root)?;
            let ResourceUse { declared, board, external_usage, overridden } = &used;
            console.print(&resource_view::as_section(
                declared,
                board,
                external_usage,
                overridden,
            ));
            Ok(true)
        }
        "resource hold" => {
            let id = ResourceId::new(arguments.needed("id")?)?;
            let note = arguments.text("note").unwrap_or_default();
            resources::hold(root, &id, &arguments.actor()?, note)?;
            console.print_line(theme::changed(&id.to_string(), "held by you", note));
            let how = format!("when you are done: cwk resource release --id {id}");
            console.print_line(theme::note(&how));
            Ok(true)
        }
        "resource release" => {
            let id = ResourceId::new(arguments.needed("id")?)?;
            resources::release(root, &id, &arguments.actor()?)?;
            console.print_line(theme::changed(&id.to_string(), "released", ""));
            Ok(true)
        }
        "hook started" => hook::answer_start(console, &arguments),
        "hook before-command" => hook::answer_command(console, &arguments),
        "motor next" => {
            let preview = QueuePreview::read(root, arguments.slots())?;
            let QueuePreview { plan, board, paused, .. } = &preview;
            console.print(&motor_view::as_preview(plan, board, paused));
            Ok(true)
        }
        "motor status" => {
            console.print_line(motor_view::as_status(running(root).as_ref()));
            Ok(true)
        }
        "motor once" | "motor start" | "motor stop" => {
            if command != "motor stop" {
                unpack(console)?;
            }
            motor::run(console, command, &arguments)
        }
        "task attach" => {
            let id = arguments.task_id()?;
            for event in &acting::change_board(command, &arguments)?.events {
                let text = change::event_text(event);
                console.print_line(theme::success(&format!("{id}  {text}")));
            }
            Ok(true)
        }
        _ => {
            let changed = acting::change_board(command, &arguments)?;
            console.print_lines(change::as_lines(&changed));
            Ok(true)
        }
    }
}

/// Start an agent on a task, and say which one if the settings do not.
fn start_task(console: &Console, arguments: &Arguments) -> Result<bool> {
    let (root, id) = (arguments.board.as_path(), arguments.task_id()?);
    unpack(console)?;
    let change = acting::actions(arguments)?.start(&id, &PromptWriter { root })?;
    console.print_lines(change::as_lines(&change));
    let roles = change.tasks.first().map(|task| &task.role).into_iter();
    motor::print_default_agents(console, root, roles)?;
    Ok(true)
}

/// Make a board here. Say what there is now, and what the person can do next.
fn start_board(console: &Console, root: &Path, arguments: &Arguments) -> Result<bool> {
    let prefix = arguments.text("prefix").map(TaskPrefix::new).transpose()?;
    let started = new_board::create(root, prefix.as_ref(), arguments.text("remote"))?;
    console.print_line(theme::success(&format!("board at {}", root.display())));
    let StartedBoard { base, prefix, role_count, engine_files, .. } = &started;
    let branch = &started.board_branch;
    let sending = match &started.remote {
        None => "it is on this machine only: cwk init --remote ADDRESS".to_string(),
        Some(remote) => format!(
            "nothing is sent by itself. To send it to {remote}: git -C {} push",
            root.display()
        ),
    };
    for line in [
        format!("work starts from branch {base}"),
        format!("new tasks are named {prefix}-…"),
        format!("the board is kept in git, on its own branch {branch}"),
        sending,
        format!("{role_count} roles come with the engine: cwk role list"),
        format!("your own roles go into {}/roles", root.display()),
        format!("the files of the engine are in {engine_files}"),
        "next: cwk room, to plan the work".to_string(),
    ] {
        console.print_line(theme::note(&line));
    }
    if !started.is_guarded {
        console.print_line(theme::warning(&format!(
            "the project has a pre-push hook of its own, so `git push --all` would send \
             {branch} too"
        )));
    }
    Ok(true)
}

/// Write the files of the engine where agents open them, and say so if any was written.
fn unpack(console: &Console) -> Result<()> {
    if let Some(folder) = library::unpack()? {
        let folder = folder.display();
        console.print_aside(theme::note(&format!(
            "the roles, skills and documents of the engine are in {folder} now"
        )));
    }
    Ok(())
}
