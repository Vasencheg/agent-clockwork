//! Where agents run: as plain processes that are not followed, or in terminals of `hc`.
//! A host starts an agent, says how it is doing, tells it something, and ends it.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{env, fs, thread};

use cwk_domain::agent_status::AgentStatus;
use cwk_domain::failure::{Result, fail};
use cwk_domain::names::RoleName;

use crate::{brief_command, herdr_core, running_agents};

/// How long a program may take to answer a short question.
const TIMEOUT: Duration = Duration::from_secs(15);

/// An agent program to start.
pub struct Launch<'a> {
    pub command: Vec<String>,
    /// The ID of its task or of the room. Its terminal has the same name.
    pub agent: &'a str,
    pub role: &'a RoleName,
    pub board: &'a Path,
    /// The folder it works in.
    pub folder: &'a Path,
    pub environment: Vec<(&'static str, String)>,
}

/// Where agents run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Host {
    /// As a plain process, which is not followed.
    Process,
    /// In a terminal of `hc`.
    HerdrCore,
}

impl Host {
    pub const ALL: [Host; 2] = [Host::Process, Host::HerdrCore];

    /// Return the word for the host in the settings.
    pub fn as_text(self) -> &'static str {
        match self {
            Host::Process => "process",
            Host::HerdrCore => "herdr-core",
        }
    }

    /// Return the host that a setting names, or `None`.
    pub fn from_text(word: &str) -> Option<Host> {
        Host::ALL.into_iter().find(|host| host.as_text() == word)
    }

    /// Return whether the host itself is on this machine.
    pub fn is_installed(self) -> bool {
        match self {
            Host::Process => true,
            Host::HerdrCore => is_on_path("hc"),
        }
    }

    /// Return the path of a program as an agent on this host finds it. It may have
    /// another `PATH` than this command, so the host is asked.
    pub fn find_program(self, name: &str) -> Option<String> {
        self.answer_of(&["sh", "-c", &format!("command -v {name}")]).ok()
    }

    /// Return why a program cannot be run there, or `None` if it can.
    pub fn why_fails(self, program: &str) -> Option<String> {
        self.answer_of(&[program, "--help"]).err().map(|failure| failure.because)
    }

    /// Return why the host runs nothing at all, or `None` if it does.
    pub fn why_silent(self) -> Option<String> {
        self.answer_of(&["true"]).err().map(|failure| failure.because)
    }

    /// Return what a short command prints where agents run.
    fn answer_of(self, words: &[&str]) -> Result<String> {
        match self {
            Host::Process => {
                let mut command = Command::new(words[0]);
                command.args(&words[1..]);
                brief_command::answer_of(command, TIMEOUT)
            }
            Host::HerdrCore => herdr_core::answer_of(words),
        }
    }

    /// Return whether agents there have a terminal that a person can open.
    pub fn has_terminal(self) -> bool {
        self == Host::HerdrCore
    }

    /// Return the command that opens the terminal of an agent, or `None` where agents
    /// have none.
    pub fn attach_command(self, agent: &str) -> Option<Vec<String>> {
        match self {
            Host::Process => None,
            Host::HerdrCore => {
                Some(["hc", "attach", agent].map(ToString::to_string).to_vec())
            }
        }
    }

    /// Return how a person gives the host their own environment, if it needs that.
    pub fn environment_hint(self) -> &'static str {
        match self {
            Host::Process => "",
            Host::HerdrCore => {
                "If it works in your terminal, restart the server from there: `hc \
                 server stop`, then `hc server start`. That ends what runs in it."
            }
        }
    }

    /// Start an agent program, and do not wait for it.
    pub fn start(self, launch: &Launch) -> Result<()> {
        match self {
            Host::Process => start_process(launch),
            Host::HerdrCore => herdr_core::start(launch),
        }
    }

    /// Return the state of the agent with that name on that board.
    pub fn status_of(self, agent: &str, board: &Path) -> AgentStatus {
        match self {
            Host::Process => AgentStatus::Untracked {
                because: format!(
                    "process does not track the agents it starts, so the state of \
                     {agent} is unknown. Choose another host under [host] in settings."
                ),
            },
            Host::HerdrCore => herdr_core::status_of(agent, board),
        }
    }

    /// Write a message to an agent that waits for one.
    pub fn send_text(self, agent: &str, text: &str) -> Result<()> {
        match self {
            Host::Process => fail(format!(
                "process cannot send messages to a running agent, so {agent} was not \
                 told."
            )),
            Host::HerdrCore => herdr_core::send_text(agent, text),
        }
    }

    /// End an agent. Its terminal is closed, and then the program if it goes on: it
    /// does where it runs in a container.
    pub fn stop(self, agent: &str, board: &Path) -> Result<()> {
        if self == Host::HerdrCore {
            herdr_core::close(agent, board);
        }
        running_agents::end(board, agent)
    }
}

fn is_on_path(program: &str) -> bool {
    let is_program = |folder: PathBuf| {
        let details = fs::metadata(folder.join(program));
        details.is_ok_and(|metadata| {
            metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
        })
    };
    env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(is_program)
}

/// Start a program without a terminal. It goes on after the terminal of this command is
/// closed, because `setsid` takes it out of there.
fn start_process(launch: &Launch) -> Result<()> {
    let mut command = Command::new("setsid");
    command.args(&launch.command).current_dir(launch.folder);
    command.envs(launch.environment.iter().map(|(name, value)| (name, value)));
    match command.spawn() {
        Ok(mut agent) => {
            // A program that has ended stays in the list of the system until its parent
            // asks about it.
            thread::spawn(move || agent.wait());
            Ok(())
        }
        Err(error) => fail(format!(
            "could not run 'setsid', which starts agents without a terminal: {error}."
        )),
    }
}
