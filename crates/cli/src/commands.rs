//! All commands with their options: the one place where they are declared.
//!
//! The help and the refusals of a mistyped line are made from this declaration, so they
//! cannot name an option that does not exist.

use clap::builder::RangedU64ValueParser;
use clap::{Arg, ArgAction, Command, value_parser};
use cwk_domain::contract::ProvenanceKind;
use cwk_domain::conversation::Provider;
use cwk_domain::stage::{Priority, TaskKind};
use cwk_domain::task::HaltKind;

const RAW_HELP: &str = "print the exact text the agent gets";

/// The options of a new task that name its branch. One of them is needed.
pub const BRANCH_OPTIONS: [&str; 2] = ["branch", "parent"];

/// The options that cannot be given together with the one before them.
pub const ALTERNATIVES: [&str; 2] = ["merge", "no"];

/// Return `cwk` with all its commands.
pub fn cwk() -> Command {
    let commands = [
command("init", "start a board here").args([option("prefix", "LETTERS", "what the names of new tasks begin with, as in `acm` for acm-1a2b (default: from the name of the folder)"), option("remote", "ADDRESS", "a repository for the board alone, which you can send it to; nothing is sent by itself")]),
command("board", "show the tasks and what blocks them").args([flag("finished", "show finished work instead, the latest first"), flag("abandoned", "show abandoned work instead, with the reasons"), flag("all", "show the work, what is finished and what is abandoned"), option("last", "N", "how many finished or abandoned goals to show (default: 20)").value_parser(at_least_one()), flag("watch", "keep it on the screen, read afresh, until Ctrl+C")]),
command("answer", "answer questions put to you, accept finished work or send it back").arg(option("id", "ID", "task ID (default: all that waits for you)")),
command("room", "talk with the agent that plans, or look in on one at work").args([option("id", "ID", "open the terminal of the agent on this task"), option("role", "ROLE", "the planning role that gets the room, if there are several").conflicts_with("id"), flag("fresh", "start a new conversation; the old one is not resumed").conflicts_with("id")]),
subject("task", "create, start, hand over and accept tasks", task_commands()),
command("ipc", "the same commands for an agent: plain text, only what it may use"),
subject("agent", "show the supported agents and which are installed", agent_commands()),
subject("settings", "show what can be set, and where", settings_commands()),
subject("hook", "callbacks from the agent programs, not typed by hand", hook_commands()),
subject("proposal", "suggest work that is not planned yet", proposal_commands()),
subject("resource", "declare limited resources and see who holds them", resource_commands()),
subject("motor", "run the loop that starts tasks and delivers news", motor_commands()),
subject("role", "show the roles and the prompt each one gets", role_commands()),
subject("knowledge", "keep what a role has found out for later sessions", knowledge_commands())
];
    Command::new("cwk")
        .about("Agent Clockwork: a crew of agents for your project. Wind it up and let it run.")
        .disable_help_flag(true)
        .disable_help_subcommand(true)
        .args([
            help(),
            option("board", "PATH", "board directory"),
            acting_role(),
            version(),
        ])
        .subcommands(commands)
}

/// Return `cwk` as an agent has it: it gets one answer, which is plain text, and does
/// not watch a screen.
pub fn cwk_for_agents() -> Command {
    let without_raw = |subject: Command| {
        subject
            .mut_subcommand("prompt", |prompt| without_option("prompt", &prompt, "raw"))
    };
    cwk()
        .mut_subcommand("board", |board| without_option("board", &board, "watch"))
        .mut_subcommand("task", without_raw)
        .mut_subcommand("role", without_raw)
}

/// Return a command that does not take one of its options.
fn without_option(name: &'static str, whole: &Command, option: &str) -> Command {
    let arguments = whole.get_arguments().filter(|other| other.get_id() != option);
    let arguments: Vec<Arg> = arguments.cloned().collect();
    let summary = whole.get_about().map(ToString::to_string).unwrap_or_default();
    Command::new(name)
        .about(summary)
        .disable_help_flag(true)
        .disable_help_subcommand(true)
        .args_override_self(true)
        .args(arguments)
}

/// Return a subject with its commands.
fn subject(
    name: &'static str,
    summary: &'static str,
    commands: Vec<Command>,
) -> Command {
    command(name, summary).subcommands(commands)
}

/// Return one command. The role can be named at its end too.
fn command(name: &'static str, summary: &'static str) -> Command {
    Command::new(name)
        .about(summary)
        .disable_help_flag(true)
        .disable_help_subcommand(true)
        // The last one counts where an option is given twice.
        .args_override_self(true)
        .args([help(), acting_role()])
}

fn help() -> Arg {
    Arg::new("help").long("help").short('h').action(ArgAction::Help).hide(true)
}

fn version() -> Arg {
    let summary = "print the version of the engine";
    Arg::new("version").long("version").help(summary).action(ArgAction::SetTrue)
}

fn acting_role() -> Arg {
    // It stands last in the help of every command.
    option("as", "ROLE", "role you act in (default: you are a person)")
        .display_order(LAST)
}

const LAST: usize = 1000;

/// Return an option with a value.
fn option(name: &'static str, value: &'static str, summary: &'static str) -> Arg {
    Arg::new(name).long(name).value_name(value).help(summary)
}

/// Return an option that the command cannot do without.
fn needed_option(
    name: &'static str,
    value: &'static str,
    summary: &'static str,
) -> Arg {
    option(name, value, summary).required(true)
}

/// Return an option without a value.
fn flag(name: &'static str, summary: &'static str) -> Arg {
    Arg::new(name).long(name).help(summary).action(ArgAction::SetTrue)
}

/// Return a text that is typed without a name.
fn positional(name: &'static str, summary: &'static str) -> Arg {
    Arg::new(name).help(summary).required(true)
}

fn own_task() -> Arg {
    option("id", "ID", "task ID (default: the task this agent is on)")
}

fn slots() -> Arg {
    let summary = "how many agents may run at once (default: 1). While they share one \
                   checkout, it is always 1";
    option("slots", "N", summary).value_parser(at_least_one())
}

/// Accept a number typed where none at all makes no sense.
fn at_least_one() -> RangedU64ValueParser {
    value_parser!(u64).range(1..)
}

/// Return the options that describe a new task.
fn draft_options() -> Vec<Arg> {
    vec![
        needed_option("role", "ROLE", "who does it: `cwk role list`"),
        option("kind", "KIND", "kind of work (default: task)")
            .value_parser(TaskKind::ALL.map(TaskKind::as_text)),
        option("brief", "BRIEF", "the description: what to do and when it is done"),
        option("branch", "NAME", "git branch, as in feat/factory-reset"),
        option(
            "parent",
            "ID",
            "the goal it is a part of; without --branch it takes the branch of the goal",
        ),
        option("priority", "PRIORITY", "priority (default: normal)")
            .value_parser(Priority::ALL.map(Priority::as_text)),
        option(
            "gives",
            "NAME:TYPE",
            "what it delivers, as in code:file; may be repeated",
        )
        .action(ArgAction::Append),
        option("needs", "ID.NAME", "what another task delivers to it; may be repeated")
            .action(ArgAction::Append),
        option("takes", "RESOURCE", "limited resource the task needs while it runs")
            .action(ArgAction::Append),
    ]
}

fn task_commands() -> Vec<Command> {
    vec![
command("new", "create a task").arg(positional("title", "the task in a few words")).args(draft_options()),
command("show", "show one task in full").arg(own_task()),
command("diff", "show what the work on the task changes, by its branch").args([own_task(), flag("files", "only the names of the files")]),
command("start", "start an agent on the task").arg(own_task()),
command("prompt", "print the full prompt an agent gets for the task").args([own_task(), flag("raw", RAW_HELP)]),
command("hand-off", "deliver what was promised").args([own_task(), needed_option("report", "REPORT", "what was done, checked and left out"), option("despite", "WHY", "reason to go on although a check failed"), option("delivers", "NAME=VALUE", "a promised value; may be repeated").action(ArgAction::Append), option("how", "HOW", "how the values were made: by code, by hand, or outside this board. Required with --delivers").value_parser(ProvenanceKind::ALL.map(ProvenanceKind::as_text)), option("source", "SOURCE", "where the values came from: the program, the person, the datasheet or the bench. Required with --delivers")]),
command("send-back", "send delivered work back with a reason").args([own_task(), needed_option("reason", "REASON", "what has to change")]),
command("accept", "accept delivered work and close it").args([own_task(), needed_option("report", "REPORT", "why the result is good"), option("despite", "WHY", "reason to go on although a check failed")]),
command("checkpoint", "commit the work done so far and record it").args([own_task(), needed_option("message", "TEXT", "what this increment was"), option("files", "PATH", "only these files (default: all tracked files that changed)").action(ArgAction::Append)]),
command("attach", "attach a log, a trace or a capture to the task").args([own_task(), needed_option("name", "NAME", "file name to keep it under"), option("file", "PATH", "file to read (default: standard input)")]),
command("ask", "ask a question; the answer arrives on the task").args([own_task(), needed_option("text", "TEXT", "the question"), option("to", "ROLE", "a role, or `person` (default: the author of the task)"), flag("merge", "ask the person to agree to merging the branch as it is now").conflicts_with("to")]),
command("answer", "answer the question on a task").args([own_task(), option("text", "TEXT", "the answer; with `--yes` or `--no` it can be omitted"), flag("yes", "agree to a merge"), flag("no", "refuse a merge").conflicts_with("yes")]),
command("halt", "stop a task with a reason").args([own_task(), needed_option("reason", "REASON", "why it cannot go on"), option("kind", "KIND", "what stops it (default: escalation)").value_parser(HaltKind::ALL.map(HaltKind::as_text))]),
command("lift", "let a stopped task go on").arg(own_task()),
command("edit", "change a task that no agent has begun").args([own_task(), option("brief", "BRIEF", "the new description, in place of the old one"), option("needs", "ID.NAME", "what it has to wait for too; may be repeated").action(ArgAction::Append), option("without", "ID.NAME", "what it needs no more; may be repeated").action(ArgAction::Append)]),
command("priority", "change the priority of a task").args([own_task(), needed_option("to", "TO", "the new priority").value_parser(Priority::ALL.map(Priority::as_text))]),
command("branch", "name the branch of a task, or rename it").args([own_task(), needed_option("to", "NAME", "git branch, as in feat/factory-reset")]),
command("abandon", "give up a task with a reason").args([own_task(), needed_option("reason", "REASON", "why it is given up")])]
}

fn agent_commands() -> Vec<Command> {
    vec![command("list", "list the agents and the roles that use them")]
}

fn settings_commands() -> Vec<Command> {
    vec![
        command("show", "show the settings that count here, and where each was set"),
        command("example", "print every setting with its default"),
    ]
}

fn hook_commands() -> Vec<Command> {
    vec![
        command("started", "an agent program reports a new conversation").args([
            own_task(),
            needed_option("agent", "AGENT", "which agent program")
                .value_parser(Provider::ALL.map(Provider::as_text)),
        ]),
        command("before-command", "an agent program is about to run a shell command")
            .arg(
                needed_option("agent", "AGENT", "which agent program")
                    .value_parser(Provider::ALL.map(Provider::as_text)),
            ),
    ]
}

fn proposal_commands() -> Vec<Command> {
    vec![
        command("new", "file a proposal").args([
            positional("title", "the proposal in a few words"),
            option("why", "WHY", "why it should be done"),
            option(
                "about",
                "ID",
                "task it came up on (default: the task this agent is on)",
            ),
        ]),
        command("show", "show one proposal in full").arg(needed_option(
            "id",
            "ID",
            "which one",
        )),
        command("list", "list proposals and their decisions"),
        command("take", "turn a proposal into a task")
            .arg(needed_option("id", "ID", "which one"))
            .args(draft_options()),
        command("reject", "reject a proposal with a reason").args([
            needed_option("id", "ID", "which one"),
            needed_option("reason", "REASON", "why it is turned down"),
        ]),
    ]
}

fn resource_commands() -> Vec<Command> {
    vec![
        command("declare", "declare a resource and how many there are").args([
            needed_option("id", "ID", "resource name"),
            option("capacity", "N", "how many there are (default: as it was, or 1)")
                .value_parser(value_parser!(i64))
                .allow_negative_numbers(true),
            option(
                "description",
                "TEXT",
                "what it is and how to reach it, told to the agent whose task takes it",
            ),
        ]),
        command("list", "list resources and who holds them"),
        command("hold", "take a resource for yourself").args([
            needed_option("id", "ID", "which one"),
            option("note", "NOTE", "what for, shown to who waits"),
        ]),
        command("release", "free a resource that you hold").arg(needed_option(
            "id",
            "ID",
            "which one",
        )),
        command("undeclare", "remove a resource").arg(needed_option(
            "id",
            "ID",
            "which one",
        )),
    ]
}

fn motor_commands() -> Vec<Command> {
    vec![
        command("next", "show what would start now and what is next in line")
            .arg(slots()),
        command("start", "start the motor in the background").args([
            slots(),
            flag("foreground", "stay in this terminal and print each round"),
        ]),
        command("status", "show whether a motor is running and since when"),
        command("stop", "stop the motor after the current round"),
        command("once", "run a single round").arg(slots()),
    ]
}

fn role_commands() -> Vec<Command> {
    vec![
        command("list", "list the roles on this board"),
        command(
            "check",
            "check that a role can work, and that what its file names exists",
        )
        .arg(needed_option("id", "ID", "role name")),
        command("install", "take roles from a folder or a repository onto this board")
            .args([
                needed_option(
                    "from",
                    "SOURCE",
                    "folder, or address of a git repository",
                ),
                option("folder", "FOLDER", "take the roles in this folder of it"),
                option("id", "ID", "take only this role"),
                flag("replace", "let a role take the place of one with its name"),
            ]),
        command("prompt", "print the full prompt of a role")
            .args([needed_option("id", "ID", "role name"), flag("raw", RAW_HELP)]),
    ]
}

fn knowledge_commands() -> Vec<Command> {
    let role = || {
        let summary = "whose notes; an agent may name another role only if it plans";
        option("role", "ROLE", summary)
    };
    vec![
        command(
            "list",
            "list your role's notes; for a person, the notes of every role",
        )
        .arg(role()),
        command("show", "show one note in full")
            .args([needed_option("id", "ID", "topic of the note"), role()]),
        command("write", "write a note, or replace it").args([
            needed_option("id", "ID", "topic of the note; an existing one is replaced"),
            role(),
            positional("text", "what you found out"),
        ]),
    ]
}
