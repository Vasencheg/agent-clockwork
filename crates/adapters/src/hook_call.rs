//! What an agent program sends to a hook of the engine, and what it expects back. Both
//! are JSON, and each program has its own names for the same. For `opencode` a plugin of
//! the engine sends it, and expects a plain text back.

use cwk_domain::conversation::Provider;
use serde_json::{Value, json};

use crate::hook_format::HookEvent;

/// How many characters of an answer `claude` gives to its agent.
const CLAUDE_LIMIT: usize = 10_000;

/// A call of a hook by an agent program.
pub struct HookCall {
    provider: Provider,
    payload: Value,
}

/// The conversation that an agent program says it is in.
pub struct ReportedSession {
    pub name: String,
    pub is_of_subagent: bool,
    /// It went on before, and only a summary of it is left to the agent.
    pub is_shortened: bool,
}

/// A command that an agent is about to run in a shell.
pub struct ShellCall {
    pub line: String,
    /// Where it starts, if the program says so. An earlier `cd` stays in force.
    pub folder: Option<String>,
}

impl HookCall {
    /// Read what a program sent. What cannot be read holds nothing.
    pub fn read(provider: Provider, payload: &str) -> HookCall {
        let payload = serde_json::from_str(&without_split_emoji(payload));
        HookCall { provider, payload: payload.unwrap_or_default() }
    }

    fn text_at(&self, place: &str) -> Option<&str> {
        self.payload.pointer(place)?.as_str()
    }

    /// Return the conversation, or `None` if it is not named.
    pub fn session(&self) -> Option<ReportedSession> {
        let root = &self.payload["rootConversationId"];
        let (key, is_of_subagent) = match self.provider {
            // A subagent does not call this hook.
            Provider::Claude => ("/session_id", false),
            Provider::Agy => {
                let own = &self.payload["conversationId"];
                ("/conversationId", !root.is_null() && root != own)
            }
            Provider::Opencode => ("/sessionID", self.text_at("/parentID").is_some()),
        };
        let name = self.text_at(key)?.trim().to_string();
        let is_shortened = match self.provider {
            Provider::Claude => self.text_at("/source") == Some("compact"),
            Provider::Agy => false,
            Provider::Opencode => self.payload["isShortened"] == true,
        };
        (!name.is_empty()).then_some(ReportedSession {
            name,
            is_of_subagent,
            is_shortened,
        })
    }

    /// Return the command for the shell, or `None` if the call does not name one where
    /// this program is known to put it.
    pub fn shell_call(&self) -> Option<ShellCall> {
        let (line, folder) = match self.provider {
            Provider::Claude => ("/tool_input/command", "/cwd"),
            Provider::Agy => ("/toolCall/args/CommandLine", "/toolCall/args/Cwd"),
            Provider::Opencode => ("/command", "/workdir"),
        };
        Some(ShellCall {
            line: self.text_at(line)?.to_string(),
            folder: self.text_at(folder).map(ToString::to_string),
        })
    }
}

/// Return whether the hook of a program can carry a text whole.
pub fn fits(provider: Provider, text: &str) -> bool {
    provider != Provider::Claude || text.chars().count() <= CLAUDE_LIMIT
}

/// Return what the hook prints at the start, so that the agent reads this text.
pub fn answer(provider: Provider, text: &str) -> String {
    match provider {
        Provider::Claude => json!({"hookSpecificOutput": {
            "hookEventName": HookEvent::Started.key(),
            "additionalContext": text,
        }})
        .to_string(),
        Provider::Agy => {
            json!({"injectSteps": [{"ephemeralMessage": text}]}).to_string()
        }
        Provider::Opencode => text.to_string(),
    }
}

/// Return what the hook prints so that the command is not run, and the agent learns
/// why.
pub fn refusal(provider: Provider, because: &str) -> String {
    match provider {
        Provider::Claude => json!({"hookSpecificOutput": {
            "hookEventName": HookEvent::BeforeCommand.key(),
            "permissionDecision": "deny",
            "permissionDecisionReason": because,
        }})
        .to_string(),
        Provider::Agy => json!({"decision": "deny", "reason": because}).to_string(),
        Provider::Opencode => because.to_string(),
    }
}

/// Replace half a character with a mark. JSON writes an emoji as two codes, and a
/// program that cuts a text may leave one of them, which `serde_json` refuses.
fn without_split_emoji(payload: &str) -> String {
    let mut whole = String::with_capacity(payload.len());
    let mut rest = payload;
    while let Some(place) = rest.find('\\') {
        whole.push_str(&rest[..place]);
        rest = &rest[place..];
        let length = match (code_at(rest), rest.get(6..).and_then(code_at)) {
            (Some(0xD800..=0xDBFF), Some(0xDC00..=0xDFFF)) => 12,
            (Some(0xD800..=0xDFFF), _) => {
                whole.push_str("\\ufffd");
                rest = &rest[6..];
                continue;
            }
            // The character after a backslash belongs to it, also another backslash.
            _ => 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
        };
        whole.push_str(&rest[..length]);
        rest = &rest[length..];
    }
    whole + rest
}

/// Return the code that the text begins with, as in `\ud83d`.
fn code_at(text: &str) -> Option<u32> {
    u32::from_str_radix(text.strip_prefix("\\u")?.get(..4)?, 16).ok()
}
