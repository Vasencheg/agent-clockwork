//! Claude Code, the program `claude`.
//!
//! It takes the skills of the engine as a plugin, and keeps its hooks in the settings of
//! the project.

use std::path::Path;

use cwk_domain::failure::Result;
use cwk_domain::names::ModelName;
use serde_json::json;

use super::{ProgramLaunch, ProgramStart, ProviderAdapter};
use crate::hook_call::{HookPayload, ReportedSession, ShellCall};
use crate::hook_format::{HookEvent, HookFormat};
use crate::hooks::HookWriter;
use crate::store::write_changed;
use crate::{random, version};

/// How many characters of an answer it gives to its agent.
const ANSWER_LIMIT: usize = 10_000;

pub struct Claude;

impl ProviderAdapter for Claude {
    fn skills_folder(&self) -> &'static str {
        ".claude/skills"
    }

    fn skills_folder_of_person(&self) -> &'static str {
        ".claude/skills"
    }

    /// It takes the folder as a plugin.
    fn add_to_assets(&self, assets: &Path) -> Result<()> {
        let plugin = json!({ "name": "cwk", "version": version::NUMBER });
        write_changed(&assets.join(".claude-plugin/plugin.json"), &plugin.to_string())
            .map(drop)
    }

    fn new_session_name(&self) -> Result<Option<String>> {
        random::uuid().map(Some)
    }

    /// Its short names and full names change with each version, so it checks them itself.
    fn check_model(&self, _: &ModelName) -> Result<()> {
        Ok(())
    }

    fn launch(&self, start: &ProgramStart) -> ProgramLaunch {
        let mut launch = ProgramLaunch::default();
        launch.words.push("--dangerously-skip-permissions".to_string());
        // More than one tool may follow, so the prompt must not.
        let questions = (!start.is_in_room).then(|| "AskUserQuestion".to_string());
        launch.add("--disallowed-tools", questions);
        // It would ask the person about a folder of `--add-dir`, and wait.
        launch.add("--plugin-dir", Some(start.assets.display().to_string()));
        if let Some(session) = start.session {
            let option = if session.is_resumed { "--resume" } else { "--session-id" };
            launch.add(option, Some(session.name.clone()));
        }
        launch.add("--model", start.model());
        launch.add("--effort", start.effort());
        launch.words.push(start.prompt.to_string());
        launch
    }

    fn is_agent(&self, _: &[String]) -> bool {
        true
    }

    fn install_hooks(&self, writer: &HookWriter) -> Result<()> {
        writer.write(&HookFormat {
            file: ".claude/settings.local.json",
            section: "hooks",
            shell_tool: "Bash",
            groups_all: true,
        })
    }

    /// A subagent does not call this hook.
    fn session(&self, payload: &HookPayload) -> Option<ReportedSession> {
        ReportedSession {
            name: payload.text_at("/session_id")?.to_string(),
            is_of_subagent: false,
            is_shortened: payload.text_at("/source") == Some("compact"),
        }
        .if_named()
    }

    fn shell_call(&self, payload: &HookPayload) -> Option<ShellCall> {
        payload.shell_call_at("/tool_input/command", "/cwd")
    }

    fn fits(&self, text: &str) -> bool {
        text.chars().count() <= ANSWER_LIMIT
    }

    fn answer(&self, text: &str) -> String {
        json!({"hookSpecificOutput": {
            "hookEventName": HookEvent::Started.key(),
            "additionalContext": text,
        }})
        .to_string()
    }

    fn refusal(&self, because: &str) -> String {
        json!({"hookSpecificOutput": {
            "hookEventName": HookEvent::BeforeCommand.key(),
            "permissionDecision": "deny",
            "permissionDecisionReason": because,
        }})
        .to_string()
    }
}
