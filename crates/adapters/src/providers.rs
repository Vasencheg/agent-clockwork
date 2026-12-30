//! What an agent program has to answer for, so that the engine can use it.
//!
//! Each program has one module under `providers/`, with all that is known about it: how
//! it is started, where it looks for skills, and how it calls the engine back. Nothing
//! else in the engine asks which program it has, and a test looks for that. For a new
//! program, write its module, and add it to `Provider` and to `adapter_of`.

mod agy;
mod claude;
mod opencode;

use std::path::Path;

use cwk_domain::conversation::{Provider, Session};
use cwk_domain::failure::Result;
use cwk_domain::names::ModelName;
use cwk_domain::setup::Setup;

use crate::hook_call::{HookPayload, ReportedSession, ShellCall};
use crate::hooks::HookWriter;

/// What an agent program is started with.
pub struct ProgramStart<'a> {
    pub setup: &'a Setup,
    /// The folder with the files of the engine, where its skills are.
    pub assets: &'a Path,
    /// The first message.
    pub prompt: &'a str,
    pub session: Option<&'a Session>,
    /// Only in the room a person sits in front of it, whom it may ask there.
    pub is_in_room: bool,
    pub has_terminal: bool,
    /// The folder it works in.
    pub folder: &'a Path,
    /// The project of the person, if they allow that a program which trusts it trusts
    /// `folder` too. The engine has made that one.
    pub trusted_with: Option<&'a Path>,
}

impl ProgramStart<'_> {
    /// Return the conversation that it goes on with, or `None` for a new one.
    fn resumed_session(&self) -> Option<&Session> {
        self.session.filter(|session| session.is_resumed)
    }

    fn model(&self) -> Option<String> {
        self.setup.model.as_ref().map(ToString::to_string)
    }

    fn effort(&self) -> Option<String> {
        self.setup.effort.map(|effort| effort.as_text().to_string())
    }
}

/// How an agent program is started.
#[derive(Default)]
pub struct ProgramLaunch {
    /// The words after its name.
    pub words: Vec<String>,
    pub variables: Vec<(&'static str, String)>,
}

impl ProgramLaunch {
    /// Add an option, if there is a value for it.
    fn add(&mut self, option: &str, value: Option<String>) {
        if let Some(value) = value {
            self.words.extend([option.to_string(), value]);
        }
    }
}

/// One agent program, as the engine uses it.
///
/// Each question here makes sense for every program. What only one of them has is known
/// in its module alone. No answer has a default: who adds a program has to find it out.
pub trait ProviderAdapter {
    /// Return the folder in a project where the program looks for the skills of its
    /// people.
    fn skills_folder(&self) -> &'static str;

    /// Return the folder in the home of the person where it looks for skills too.
    fn skills_folder_of_person(&self) -> &'static str;

    /// Add to the folder with the files of the engine what the program needs to find the
    /// skills there.
    fn add_to_assets(&self, assets: &Path) -> Result<()>;

    /// Return a name for a new conversation, or `None` if the program names it itself.
    /// Then the engine learns the name only from its hook.
    fn new_session_name(&self) -> Result<Option<String>>;

    /// Refuse a model that the program cannot have by that name.
    fn check_model(&self, model: &ModelName) -> Result<()>;

    /// Return how the program is started. No one is there to allow each of its steps, so
    /// it is told not to ask.
    fn launch(&self, start: &ProgramStart) -> ProgramLaunch;

    /// Return whether a process of the program is an agent, and no helper of one. `words`
    /// are those after its name.
    fn is_agent(&self, words: &[String]) -> bool;

    /// Make the program call the engine back from a folder, before each command and when
    /// a conversation begins.
    fn install_hooks(&self, writer: &HookWriter) -> Result<()>;

    /// Return the conversation that a hook reports, or `None` if it is not named.
    fn session(&self, payload: &HookPayload) -> Option<ReportedSession>;

    /// Return the command for the shell, or `None` if the call of the hook does not name
    /// one where the program is known to put it.
    fn shell_call(&self, payload: &HookPayload) -> Option<ShellCall>;

    /// Return whether the hook can carry a text whole.
    fn fits(&self, text: &str) -> bool;

    /// Return what the hook prints at the start, so that the agent reads this text.
    fn answer(&self, text: &str) -> String;

    /// Return what the hook prints so that the command is not run, and the agent learns
    /// why.
    fn refusal(&self, because: &str) -> String;
}

/// Return what is known about a program. This is the only place that tells them apart.
pub fn adapter_of(provider: Provider) -> &'static dyn ProviderAdapter {
    match provider {
        Provider::Claude => &claude::Claude,
        Provider::Agy => &agy::Agy,
        Provider::Opencode => &opencode::Opencode,
    }
}

/// Return the name of the program as the system lists it.
pub fn binary(provider: Provider) -> &'static str {
    provider.as_text()
}
