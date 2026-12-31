//! Where agents run. A host starts an agent, says how it is doing, tells it something,
//! and ends it.
//!
//! Each has one module under `host/`, with all that is known about it. For a new one,
//! write its module, and add it to `ALL`: nothing else in the engine asks which it is.

mod herdr_core;
mod process;

use std::fmt::Debug;
use std::path::Path;

use cwk_domain::agent_status::AgentStatus;
use cwk_domain::failure::Result;
use cwk_domain::names::RoleName;

/// All hosts.
pub const ALL: [&dyn Host; 2] = [&process::Process, &herdr_core::HerdrCore];

/// The host where the settings name none.
pub const DEFAULT: &dyn Host = &herdr_core::HerdrCore;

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

/// A place where agents run.
pub trait Host: Debug + Sync {
    /// Return the word for the host in the settings.
    fn as_text(&self) -> &'static str;

    /// Return whether the host itself is on this machine.
    fn is_installed(&self) -> bool;

    /// Return what a short command prints where agents run.
    fn answer_of(&self, words: &[&str]) -> Result<String>;

    /// Return the command that opens the terminal of an agent, or `None` where agents
    /// have none.
    fn attach_command(&self, agent: &str) -> Option<Vec<String>>;

    /// Return how a person gives the host their own environment, or `None` where agents
    /// have it anyway.
    fn environment_hint(&self) -> Option<&'static str>;

    /// Start an agent program, and do not wait for it.
    fn start(&self, launch: &Launch) -> Result<()>;

    /// Return the state of the agent with that name on that board.
    fn status_of(&self, agent: &str, board: &Path) -> AgentStatus;

    /// Write a message to an agent that waits for one.
    fn send_text(&self, agent: &str, text: &str) -> Result<()>;

    /// End an agent, with its terminal if it has one.
    fn stop(&self, agent: &str, board: &Path) -> Result<()>;

    /// Return whether agents there have a terminal that a person can open.
    fn has_terminal(&self) -> bool {
        self.attach_command("").is_some()
    }

    /// Return the path of a program as an agent on this host finds it. It may have
    /// another `PATH` than this command, so the host is asked.
    fn find_program(&self, name: &str) -> Option<String> {
        self.answer_of(&["sh", "-c", &format!("command -v {name}")]).ok()
    }

    /// Return why a program cannot be run there, or `None` if it can.
    fn why_fails(&self, program: &str) -> Option<String> {
        self.answer_of(&[program, "--help"]).err().map(|failure| failure.because)
    }

    /// Return why the host runs nothing at all, or `None` if it does.
    fn why_silent(&self) -> Option<String> {
        self.answer_of(&["true"]).err().map(|failure| failure.because)
    }
}

/// Return the host that a setting names, or `None`.
pub fn from_text(word: &str) -> Option<&'static dyn Host> {
    ALL.into_iter().find(|host| host.as_text() == word)
}
