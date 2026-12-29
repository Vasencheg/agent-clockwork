//! What a role has to know, written down for its later sessions.
//!
//! A note is written by the role itself, by a planner or by the person. Who may do it is
//! decided in `application/src/library.rs`.

use crate::failure::{Result, fail};
use crate::names::{RoleName, TopicName};

/// One note. Writing about the same topic again replaces it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub role: RoleName,
    pub topic: TopicName,
    pub text: String,
}

impl Note {
    /// Return the note, or refuse one without a text.
    pub fn new(role: RoleName, topic: TopicName, text: &str) -> Result<Note> {
        if text.trim().is_empty() {
            return fail(format!(
                "{topic} has no text. Write what you found out, or do not create the \
                 note."
            ));
        }
        Ok(Note { role, topic, text: text.to_string() })
    }
}
