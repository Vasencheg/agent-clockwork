//! Antigravity CLI, the program `agy`.
//!
//! It gets the folder with the skills of the engine as one more folder of the project,
//! and keeps its hooks in a file of their own.

use std::fs;
use std::path::Path;

use cwk_domain::failure::Result;
use cwk_domain::names::ModelName;
use serde_json::{Value, json};

use super::{ProgramLaunch, ProgramStart, ProviderAdapter};
use crate::hook_call::{HookPayload, ReportedSession, ShellCall};
use crate::hook_format::HookFormat;
use crate::hooks::HookWriter;
use crate::store::write_changed;
use crate::{assets, environment};

/// The setting with the folders that it works in without asking.
const TRUSTED_FOLDERS: &str = "trustedWorkspaces";

pub struct Agy;

impl ProviderAdapter for Agy {
    fn skills_folder(&self) -> &'static str {
        ".agents/skills"
    }

    fn skills_folder_of_person(&self) -> &'static str {
        ".gemini/config/skills"
    }

    /// It looks for skills there as in a project.
    fn add_to_assets(&self, assets: &Path) -> Result<()> {
        let folder = assets.join(self.skills_folder());
        for name in assets::skill_names() {
            for (file, text) in assets::files_of_skill(&name) {
                write_changed(&folder.join(&name).join(file), text)?;
            }
        }
        Ok(())
    }

    fn new_session_name(&self) -> Result<Option<String>> {
        Ok(None)
    }

    /// Its names change with each version, so it checks them itself.
    fn check_model(&self, _: &ModelName) -> Result<()> {
        Ok(())
    }

    fn launch(&self, start: &ProgramStart) -> ProgramLaunch {
        let mut launch = ProgramLaunch::default();
        launch.words.push("--dangerously-skip-permissions".to_string());
        launch.add("--add-dir", Some(start.assets.display().to_string()));
        let resumed = start.resumed_session();
        launch.add("--conversation", resumed.map(|session| session.name.clone()));
        launch.add("--model", start.model());
        launch.add("--effort", start.effort());
        if start.trusted_with.is_some_and(trusts) {
            let folders = json!([start.folder.display().to_string()]);
            let settings = json!({ TRUSTED_FOLDERS: folders });
            launch.add("--settings", Some(settings.to_string()));
        }
        // It refuses to talk where there is no terminal.
        let option = if start.has_terminal { "-i" } else { "-p" };
        launch.add(option, Some(start.prompt.to_string()));
        launch
    }

    fn is_agent(&self, _: &[String]) -> bool {
        true
    }

    fn install_hooks(&self, writer: &HookWriter) -> Result<()> {
        writer.write(&HookFormat {
            file: ".agents/hooks.json",
            section: "agent-clockwork",
            shell_tool: "run_command",
            groups_all: false,
        })
    }

    fn session(&self, payload: &HookPayload) -> Option<ReportedSession> {
        let name = payload.text_at("/conversationId")?;
        let root = payload.value_at("/rootConversationId");
        ReportedSession {
            name: name.to_string(),
            is_of_subagent: root.is_some_and(|root| !root.is_null() && root != name),
            is_shortened: false,
        }
        .if_named()
    }

    fn shell_call(&self, payload: &HookPayload) -> Option<ShellCall> {
        payload.shell_call_at("/toolCall/args/CommandLine", "/toolCall/args/Cwd")
    }

    fn fits(&self, _: &str) -> bool {
        true
    }

    fn answer(&self, text: &str) -> String {
        json!({"injectSteps": [{"ephemeralMessage": text}]}).to_string()
    }

    fn refusal(&self, because: &str) -> String {
        json!({"decision": "deny", "reason": because}).to_string()
    }
}

/// Return whether the person told the program to trust that folder, and it would ask
/// about another one. A folder above does not count.
fn trusts(folder: &Path) -> bool {
    let Ok(home) = environment::home() else {
        return false;
    };
    let path = home.join(".gemini/antigravity-cli/settings.json");
    let settings = fs::read_to_string(path).unwrap_or_default();
    let settings: Value = serde_json::from_str(&settings).unwrap_or_default();
    let folders = settings[TRUSTED_FOLDERS].as_array().into_iter().flatten();
    folders.filter_map(Value::as_str).any(|trusted| Path::new(trusted) == folder)
}
