//! Keep the planning room of a board in `room.json`. A board has one room, and without
//! the file it was never opened.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use cwk_domain::failure::{Failure, Result};
use cwk_domain::names::{RoleName, RoomId};
use cwk_domain::room::Room;

use serde_json::json;

use crate::conversation_fields;
use crate::fenced::Fields;
use crate::store::{file_failure, read_text, write_text};

pub(crate) const FILE: &str = "room.json";

/// Return the room, or `None` if it was never opened.
pub fn read(root: &Path) -> Result<Option<Room>> {
    let path = root.join(FILE);
    if !path.exists() {
        return Ok(None);
    }
    let room = read_room(&read_text(&path)?).map_err(|failure| {
        Failure::new(format!(
            "{} cannot be read as a room: {failure}. Remove it, and the room opens a \
             new one; the tasks are not affected.",
            path.display()
        ))
    })?;
    Ok(Some(room))
}

/// Write the room down in the place of what was there.
pub fn save(root: &Path, room: &Room) -> Result<()> {
    let fields = json!({
        "id": room.id.to_string(),
        "role": room.role.to_string(),
        "conversation": room.conversation.as_ref().map(conversation_fields::write),
    });
    write_text(&root.join(FILE), &format!("{fields:#}\n"))
}

/// Remove the room, as if it was never opened.
pub fn remove(root: &Path) -> Result<()> {
    let path = root.join(FILE);
    match fs::remove_file(&path) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(file_failure(&path, &error))
        }
        _ => Ok(()),
    }
}

fn read_room(text: &str) -> Result<Room> {
    let fields = Fields::from_json(text, "a room")?;
    Ok(Room {
        id: RoomId::new(fields.text("id")?)?,
        role: RoleName::new(fields.text("role")?)?,
        conversation: conversation_fields::read(fields.get("conversation"))?,
    })
}
