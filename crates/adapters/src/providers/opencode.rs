//! OpenCode, the program `opencode`.
//!
//! It has few options, so it gets the settings of the engine in a variable. A plugin of
//! the engine, `assets/plugins/opencode`, takes the place of the hooks: what is read and
//! answered here is what that plugin sends and expects.

use std::path::Path;

use cwk_domain::failure::{Result, fail};
use cwk_domain::names::ModelName;
use serde_json::json;

use super::{ProgramLaunch, ProgramStart, ProviderAdapter};
use crate::hook_call::{HookPayload, ReportedSession, ShellCall};
use crate::hooks::HookWriter;

pub struct Opencode;

impl ProviderAdapter for Opencode {
    fn skills_folder(&self) -> &'static str {
        ".opencode/skills"
    }

    fn skills_folder_of_person(&self) -> &'static str {
        ".config/opencode/skills"
    }

    /// Its settings name the folders in there as they are.
    fn add_to_assets(&self, _: &Path) -> Result<()> {
        Ok(())
    }

    /// It takes a name too, but its own service refuses its free models in a
    /// conversation that it has not named itself.
    fn new_session_name(&self) -> Result<Option<String>> {
        Ok(None)
    }

    fn check_model(&self, model: &ModelName) -> Result<()> {
        match split_model(&model.to_string()) {
            Some(_) => Ok(()),
            None => fail("a model of opencode is written as `provider/model`"),
        }
    }

    fn launch(&self, start: &ProgramStart) -> ProgramLaunch {
        let mut launch = ProgramLaunch::default();
        launch.words.push("--auto".to_string());
        let resumed = start.resumed_session();
        launch.add("--session", resumed.map(|session| session.name.clone()));
        // The plugin sends it where the conversation is an earlier one. The window tries
        // that once, and gives up if the models are not loaded by then.
        launch.add("--prompt", resumed.is_none().then(|| start.prompt.to_string()));
        // The server that it shares with other windows has their environment, and not
        // the one of this agent.
        launch.words.push("--standalone".to_string());
        launch.variables.push(("OPENCODE_CONFIG_CONTENT", settings_for(start)));
        launch
    }

    /// It runs a server beside each window, which ends with the window.
    fn is_agent(&self, words: &[String]) -> bool {
        words.first().is_none_or(|word| word != "serve")
    }

    /// Its plugin calls the engine, and is named in the settings that it starts with.
    fn install_hooks(&self, _: &HookWriter) -> Result<()> {
        Ok(())
    }

    fn session(&self, payload: &HookPayload) -> Option<ReportedSession> {
        ReportedSession {
            name: payload.text_at("/sessionID")?.to_string(),
            is_of_subagent: payload.text_at("/parentID").is_some(),
            is_shortened: payload.value_at("/isShortened") == Some(&json!(true)),
        }
        .if_named()
    }

    fn shell_call(&self, payload: &HookPayload) -> Option<ShellCall> {
        payload.shell_call_at("/command", "/workdir")
    }

    fn fits(&self, _: &str) -> bool {
        true
    }

    fn answer(&self, text: &str) -> String {
        text.to_string()
    }

    fn refusal(&self, because: &str) -> String {
        because.to_string()
    }
}

/// Return the settings of the engine. They are added to those of the person. A folder in
/// `OPENCODE_CONFIG_DIR` would take the place of theirs.
fn settings_for(start: &ProgramStart) -> String {
    let mut settings = json!({
        "skills": [start.assets.join("skills")],
        "plugins": [{ "package": start.assets.join("plugins/opencode") }],
        // They run shell commands later, and no plugin is asked then.
        "automations": false,
    });
    if !start.is_in_room {
        // The person does not see a question in its window, and a yes given there is not
        // recorded as the answer about a merge. The agent asks on the task.
        settings["permissions"] =
            json!([{ "action": "question", "resource": "*", "effect": "deny" }]);
    }
    let mut options = json!({});
    let model = start.model();
    if let Some((provider, id)) = model.as_deref().and_then(split_model) {
        options["model"] = json!({ "providerID": provider, "id": id });
        settings["model"] = json!(model);
    }
    if let Some(effort) = start.effort() {
        options["effort"] = json!(effort);
    }
    if let Some(session) = start.resumed_session() {
        options["resumed"] = json!({ "sessionID": session.name, "text": start.prompt });
    }
    settings["plugins"][0]["options"] = options;
    settings.to_string()
}

/// Return the provider and the model in a name like `provider/model`, or `None` for
/// another one. What follows a `#` there is the effort, and that has a setting of its own.
fn split_model(name: &str) -> Option<(&str, &str)> {
    let (provider, id) = name.split_once('/')?;
    let is_whole = !provider.is_empty() && !id.is_empty() && !name.contains('#');
    is_whole.then_some((provider, id))
}
