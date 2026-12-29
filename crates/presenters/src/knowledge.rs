//! The notes of a role: their topics, one note, and what a prompt says about them. An
//! agent sees only the topics at its start, and reads a note when it needs it.

use std::collections::BTreeMap;

use cwk_domain::names::{RoleName, TopicName};
use cwk_domain::note::Note;

use crate::block::Block;
use crate::text::Text;
use crate::theme::{self, section, table};

const HINT: &str = "cwk knowledge show --id ...";

/// How many topics a prompt names before it only says how many more there are.
const MAX_TOPICS: usize = 8;

/// Frame the topics of one role, and the files whose names cannot be topics.
pub fn as_table(role: &RoleName, topics: &[TopicName], misnamed: &[String]) -> Block {
    let title = format!("Knowledge of {role}");
    if topics.is_empty() && misnamed.is_empty() {
        let text = format!(
            "{role} has no notes yet. Write down what took a while to find out, so that \
             the next session does not have to."
        );
        return section(&title, Block::Text(theme::quiet(&text)), "");
    }
    let mut parts = Vec::new();
    if !topics.is_empty() {
        let rows = topics.iter().map(|topic| vec![Text::plain(topic.to_string())]);
        parts.push(Block::Table(table(&["topic"], &[], rows.collect())));
    }
    for name in misnamed {
        parts.push(Block::Text(theme::warning(&format!(
            "{name}: not a valid topic name. Rename the file to small letters, \
             digits, hyphens and underscores."
        ))));
    }
    section(&title, Block::Group(parts), HINT)
}

/// Frame the topics of every role.
pub fn as_all_roles(all: &BTreeMap<RoleName, Vec<TopicName>>) -> Block {
    if all.is_empty() {
        let nothing = theme::quiet("There are no notes yet.");
        return section("Knowledge", Block::Text(nothing), "");
    }
    let mut rows = Vec::new();
    for (role, topics) in all {
        for topic in topics {
            let role = Text::plain(role.to_string());
            rows.push(vec![role, Text::plain(topic.to_string())]);
        }
    }
    let table = table(&["role", "topic"], &[], rows);
    section("Knowledge", Block::Table(table), HINT)
}

/// Frame one note.
pub fn as_note(note: &Note) -> Block {
    let title = format!("{}, {}", note.topic, note.role);
    section(&title, Block::Markdown(note.text.clone()), "")
}

/// Return what a prompt says about the notes of its role.
pub fn as_prompt_text(topics: &[TopicName]) -> String {
    if topics.is_empty() {
        return "Your role has no notes yet. When something took a while to find out, \
                write it down with `cwk-knowledge-save`."
            .to_string();
    }
    let shown: Vec<String> =
        topics.iter().take(MAX_TOPICS).map(ToString::to_string).collect();
    let rest = match topics.len().saturating_sub(MAX_TOPICS) {
        0 => String::new(),
        count => format!(", and {count} more"),
    };
    format!(
        "Your role has notes on: {}{rest}. Before you investigate one of these, read it \
         with `cwk-knowledge-load`.",
        shown.join(", ")
    )
}
