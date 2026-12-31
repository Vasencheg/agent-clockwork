//! What an agent program sends to a hook of the engine. It is JSON, and each program has
//! its own names for the same: they are in its module under `providers/`.

use serde_json::Value;

/// What a program sent. What cannot be read holds nothing.
pub struct HookPayload(Value);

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

impl HookPayload {
    pub fn read(payload: &str) -> HookPayload {
        let payload = serde_json::from_str(&without_split_emoji(payload));
        HookPayload(payload.unwrap_or_default())
    }

    /// Return what is at a place like `/toolCall/args`.
    pub(crate) fn value_at(&self, place: &str) -> Option<&Value> {
        self.0.pointer(place)
    }

    pub(crate) fn text_at(&self, place: &str) -> Option<&str> {
        self.value_at(place)?.as_str()
    }

    /// Return the command whose line and folder are at these places.
    pub(crate) fn shell_call_at(&self, line: &str, folder: &str) -> Option<ShellCall> {
        Some(ShellCall {
            line: self.text_at(line)?.to_string(),
            folder: self.text_at(folder).map(ToString::to_string),
        })
    }
}

impl ReportedSession {
    /// Return it, or `None` if its name is empty.
    pub(crate) fn if_named(self) -> Option<ReportedSession> {
        let name = self.name.trim().to_string();
        (!name.is_empty()).then_some(ReportedSession { name, ..self })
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
