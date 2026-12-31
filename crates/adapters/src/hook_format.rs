//! How an agent program can keep its hooks, the commands by which it calls the engine
//! back. Which program keeps them how is said in its module under `providers/`.

use serde_json::{Value, json};

/// A moment at which a program calls the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookEvent {
    /// The agent begins or goes on in a conversation.
    Started,
    /// The agent is about to run a command in a shell.
    BeforeCommand,
}

impl HookEvent {
    pub const ALL: [HookEvent; 2] = [HookEvent::Started, HookEvent::BeforeCommand];

    /// Return the command that answers it, as in `cwk hook started`.
    pub fn as_text(self) -> &'static str {
        match self {
            HookEvent::Started => "started",
            HookEvent::BeforeCommand => "before-command",
        }
    }

    /// Return the key that the programs have for it. It is the same in all of them.
    pub fn key(self) -> &'static str {
        match self {
            HookEvent::Started => "SessionStart",
            HookEvent::BeforeCommand => "PreToolUse",
        }
    }
}

/// How one program keeps its hooks.
pub struct HookFormat {
    /// The file in a project.
    pub file: &'static str,
    /// The part of the file with the hooks of the engine.
    pub section: &'static str,
    /// The tool that runs commands in a shell.
    pub(crate) shell_tool: &'static str,
    /// Whether each entry is a group of hooks, and not only those for a tool.
    pub(crate) groups_all: bool,
}

impl HookFormat {
    /// Return the entry for a hook, as the program expects it at that moment.
    pub fn entry(&self, event: HookEvent, hook: Value) -> Value {
        match event {
            HookEvent::BeforeCommand => {
                json!({ "matcher": self.shell_tool, "hooks": [hook] })
            }
            HookEvent::Started if self.groups_all => json!({ "hooks": [hook] }),
            HookEvent::Started => hook,
        }
    }
}

/// Return an entry without the hooks that `is_ours` names, or `None` if it had no
/// other.
pub fn without_ours(entry: &Value, is_ours: impl Fn(&Value) -> bool) -> Option<Value> {
    if is_ours(entry) {
        return None;
    }
    let Some(hooks) = entry["hooks"].as_array() else {
        return Some(entry.clone());
    };
    let others: Vec<Value> =
        hooks.iter().filter(|hook| !is_ours(hook)).cloned().collect();
    if others.len() == hooks.len() {
        return Some(entry.clone());
    }
    if others.is_empty() {
        return None;
    }
    let mut entry = entry.clone();
    entry["hooks"] = Value::Array(others);
    Some(entry)
}
