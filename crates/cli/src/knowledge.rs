//! `cwk knowledge`: the notes of a role.
//!
//! No task is read here, so the notes stay within reach if the file of one is damaged.

use cwk_application::library::{Library, NoteList};
use cwk_domain::failure::Result;
use cwk_domain::names::TopicName;
use cwk_presenters::{knowledge, theme};

use crate::arguments::Arguments;
use crate::console::Console;

/// Carry out one of the commands about notes.
pub fn run(console: &Console, command: &str, arguments: &Arguments) -> Result<()> {
    let library = Library { root: &arguments.board };
    let actor = arguments.actor()?;
    let named = arguments.named_role()?;
    if command == "knowledge list" {
        console.print(&match library.note_list(&actor, named)? {
            NoteList::OfAllRoles(topics) => knowledge::as_all_roles(&topics),
            NoteList::OfRole(role, topics) => {
                knowledge::as_table(&role, &topics.topics, &topics.misnamed)
            }
        });
        return Ok(());
    }
    let topic = TopicName::new(arguments.needed("id")?)?;
    if command == "knowledge show" {
        console.print(&knowledge::as_note(&library.note_for(&actor, named, &topic)?));
        return Ok(());
    }
    let text = arguments.text("text").unwrap_or_default();
    let written = library.write_note(&actor, named, topic.clone(), text)?;
    let how = if written.is_corrected { "corrected" } else { "written down" };
    console.print_line(theme::success(&format!("{topic} {how} for {}", written.role)));
    Ok(())
}
