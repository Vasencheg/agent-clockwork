//! The resources of one board that the person took for themselves.
//!
//! What a task holds follows from its stage and is not written down. That the person
//! has a bench in their hands is known only because they say so.

use std::collections::BTreeMap;
use std::path::Path;

use cwk_domain::failure::{Failure, Result};
use cwk_domain::names::ResourceId;
use serde_json::{Map, Value};

use crate::fenced::{Fields, indented};
use crate::store::{read_text, write_text};

pub(crate) const FILE_NAME: &str = "held.json";

/// What the person holds, and what for.
pub type Reservations = BTreeMap<ResourceId, String>;

/// Return what the person holds on a board.
pub fn read(root: &Path) -> Result<Reservations> {
    let path = root.join(FILE_NAME);
    if !path.is_file() {
        return Ok(Reservations::new());
    }
    let text = read_text(&path)?;
    let fields = Fields::from_json(&text, "the file");
    fields.and_then(|fields| from_fields(&fields)).map_err(|failure| {
        Failure::new(format!(
            "{} cannot be read, so nothing starts: {failure}. If you hold nothing on \
             this board, delete it.",
            path.display()
        ))
    })
}

/// Replace what the person holds on a board.
pub fn write(root: &Path, held: &Reservations) -> Result<()> {
    write_text(&root.join(FILE_NAME), &format!("{}\n", indented(as_fields(held))))
}

/// Read the names of resources with a note for each.
pub fn from_fields(fields: &Fields) -> Result<Reservations> {
    let mut held = Reservations::new();
    for (name, note) in fields.all() {
        let note = note.as_str().map_or_else(|| note.to_string(), str::to_string);
        held.insert(ResourceId::new(name)?, note);
    }
    Ok(held)
}

/// Return the names of resources with their notes as they are written down.
pub fn as_fields(held: &Reservations) -> Map<String, Value> {
    held.iter()
        .map(|(name, note)| (name.to_string(), Value::from(note.as_str())))
        .collect()
}
