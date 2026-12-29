//! Write a conversation with an agent as fields, and read it back. The file of a task
//! and that of the room both hold one.

use cwk_domain::conversation::{Conversation, Provider};
use cwk_domain::failure::{Failure, Result};
use serde_json::{Value, json};

use crate::fenced::Fields;

/// Return the fields that `read` understands.
pub fn write(conversation: &Conversation) -> Value {
    json!({
        "name": conversation.name,
        "with": conversation.provider.as_text(),
        "begun-after": conversation.losses_at_start,
        "rules": conversation.rules,
    })
}

/// Return the conversation in a value, or `None` if that is empty.
pub fn read(value: Option<&Value>) -> Result<Option<Conversation>> {
    let Some(value) = value.filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let fields = Fields::from_value(value, "a conversation")?;
    // An older file of the room has the program under another name.
    let key = if fields.get("by").is_some() { "by" } else { "with" };
    let word = fields.text(key)?;
    let provider = Provider::from_text(word)
        .ok_or_else(|| Failure::new(format!("'{word}' is not a known agent")))?;
    Ok(Some(Conversation {
        name: fields.text("name")?.to_string(),
        provider,
        losses_at_start: fields.count("begun-after")?,
        rules: fields.optional_text("rules")?.unwrap_or_default().to_string(),
    }))
}
