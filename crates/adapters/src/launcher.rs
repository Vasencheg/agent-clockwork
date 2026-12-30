//! Put an agent to work: tell the one that is there already, or start its program.
//!
//! Before a program starts, its skills and hooks are written, and the host is asked
//! whether the agent will be able to run the engine.

use std::path::{Path, PathBuf};

use cwk_domain::agent_status::AgentStatus;
use cwk_domain::conversation::{Provider, Session};
use cwk_domain::failure::{Result, fail};
use cwk_domain::names::RoleName;
use cwk_domain::setup::Setup;
use cwk_domain::variables;

use crate::folder_settings::FolderSettings;
use crate::host::{self, Host, Launch};
use crate::providers::{ProgramStart, adapter_of};
use crate::settings_file::machine_folder;
use crate::store::write_in_folder;
use crate::{hooks, prompts, providers, skills, worktrees};

/// The name by which agents run the engine.
const PROGRAM: &str = "cwk";

/// An agent to start on a task or in the room.
pub struct AgentStart<'a> {
    pub root: &'a Path,
    /// The ID of the task or of the room.
    pub agent: &'a str,
    pub is_in_room: bool,
    pub role: &'a RoleName,
    pub setup: &'a Setup,
    pub session: Option<&'a Session>,
    /// The folder it works in.
    pub folder: &'a Path,
    /// The first message.
    pub message: &'a str,
    /// The whole prompt, which is kept in a file, so that it can be read again.
    pub directive: &'a str,
    /// The digest of the rules in the prompt.
    pub rules: &'a str,
}

/// Refuse if the host is not on this machine.
pub fn check_host(host: &'static dyn Host) -> Result<()> {
    if host.is_installed() {
        return Ok(());
    }
    let installed = host::ALL.into_iter().filter(|other| other.is_installed());
    fail(format!(
        "{} is not on this machine, and agents here run in it. Install it, or choose \
         another under [host] in settings. Installed: {}.",
        host.as_text(),
        listed(installed.map(Host::as_text))
    ))
}

/// Tell the agent that is there already. Return whether there was one.
///
/// If another program goes on with the task, the agent of the earlier one is ended, and
/// its terminal is free then.
pub fn tell_running(
    host: &'static dyn Host,
    root: &Path,
    agent: &str,
    message: &str,
    has_other_program: bool,
) -> Result<bool> {
    match host.status_of(agent, root) {
        AgentStatus::Exited { .. }
        | AgentStatus::NotStarted
        | AgentStatus::Untracked { .. } => Ok(false),
        AgentStatus::Idle { .. } if has_other_program => match host.stop(agent, root) {
            Ok(()) => Ok(false),
            Err(failure) => fail(format!(
                "the agent that had {agent} before could not be ended: {failure}"
            )),
        },
        AgentStatus::Idle { .. } => match host.send_text(agent, message) {
            Ok(()) => Ok(true),
            Err(failure) => {
                fail(format!("the agent on {agent} could not be told: {failure}"))
            }
        },
        AgentStatus::Starting | AgentStatus::Working { .. } => fail(format!(
            "the agent on {agent} is still in the middle of a turn. It is told when that \
             ends."
        )),
        AgentStatus::Blocked { .. } => fail(format!(
            "the agent on {agent} is waiting for a person before it can go on. Look at \
             its terminal."
        )),
        AgentStatus::Faulted { .. } => fail(format!(
            "the agent on {agent} stopped on an error, and its terminal is still open. \
             Read the error, close the terminal, and start again."
        )),
        AgentStatus::Unreported { because } | AgentStatus::Unreachable { because } => {
            fail(format!(
                "it is not known whether {agent} still has an agent, so a second one was \
                 not started: {because}"
            ))
        }
    }
}

/// Start the program of an agent, and do not wait for it.
pub fn start(host: &'static dyn Host, order: &AgentStart) -> Result<()> {
    let AgentStart { root, agent, role, setup, folder, .. } = *order;
    let program = find_program(host, role, setup.provider)?;
    let assets = skills::publish()?;
    let failures = hooks::install(root, folder)?;
    let own = failures.iter().find(|(provider, _)| *provider == setup.provider);
    if let Some((provider, because)) = own {
        return fail(format!(
            "{} was not started: its hooks could not be written, and without them its \
             commands are not checked. {because}",
            provider.as_text()
        ));
    }
    check_engine(host)?;
    let trusted_with = project_to_trust(root, folder)?;
    let launch = adapter_of(setup.provider).launch(&ProgramStart {
        setup,
        assets: &assets,
        prompt: order.message,
        session: order.session,
        is_in_room: order.is_in_room,
        has_terminal: host.has_terminal(),
        folder,
        trusted_with: trusted_with.as_deref(),
    });
    // Before the start: a fault after it would leave an agent that the board does not
    // know of.
    write_in_folder(&prompts::directive_path(root, agent), order.directive)?;
    let board = root.canonicalize().unwrap_or(root.to_path_buf());
    let machine = machine_folder()?.canonicalize().unwrap_or_default();
    // The other one is emptied: this command may be typed where it is set.
    let (task, room) = if order.is_in_room { ("", agent) } else { (agent, "") };
    let mut environment = vec![
        (variables::ROLE, role.to_string()),
        (variables::TASK, task.to_string()),
        (variables::ROOM, room.to_string()),
        (variables::RULES, order.rules.to_string()),
        (variables::BOARD, board.display().to_string()),
        (variables::MACHINE, machine.display().to_string()),
    ];
    environment.extend(launch.variables);
    host.start(&Launch {
        command: [vec![program], launch.words].concat(),
        agent,
        role,
        board: root,
        folder,
        environment,
    })
}

/// Return the path of an agent program where agents run.
fn find_program(
    host: &'static dyn Host,
    role: &RoleName,
    provider: Provider,
) -> Result<String> {
    if let Some(path) = host.find_program(providers::binary(provider)) {
        return Ok(path);
    }
    let is_there =
        |other: &Provider| host.find_program(providers::binary(*other)).is_some();
    let installed = Provider::ALL.into_iter().filter(is_there);
    fail(format!(
        "{role} works on {}, and {} has no such agent where it runs them. It has: {}. \
         Install it, or name another in settings.",
        provider.as_text(),
        host.as_text(),
        listed(installed.map(Provider::as_text))
    ))
}

/// Refuse if an agent could not run the engine: it could not hand its work over.
pub fn check_engine(host: &'static dyn Host) -> Result<()> {
    let Some(problem) = host.why_fails(PROGRAM) else {
        return Ok(());
    };
    if let Some(because) = host.why_silent() {
        return fail(format!("{} does not answer: {because}", host.as_text()));
    }
    let fact = match host.find_program(PROGRAM) {
        None => {
            format!("`{PROGRAM}` is not installed where agents run. Install it there.")
        }
        Some(path) => {
            let problem = problem.trim_end_matches('.');
            format!("{path} fails where agents run: {problem}.")
        }
    };
    fail(match host.environment_hint() {
        Some(hint) => format!("{fact} {hint}"),
        None => fact,
    })
}

/// Return the project whose trust holds for the folder of an agent too, or `None`. The
/// engine has made that folder, and the person allows it in the settings.
fn project_to_trust(root: &Path, folder: &Path) -> Result<Option<PathBuf>> {
    let project = worktrees::project_of(root)?.folder;
    let is_made = folder.canonicalize().ok().as_ref() != Some(&project);
    let is_allowed = is_made && FolderSettings::read(root)?.are_trusted;
    Ok(is_allowed.then_some(project))
}

fn listed(names: impl Iterator<Item = &'static str>) -> String {
    let names: Vec<&str> = names.collect();
    if names.is_empty() { "none".to_string() } else { names.join(", ") }
}
