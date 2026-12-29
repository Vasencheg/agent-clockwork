//! Write a declared resource as the text of its file, and read it back. Finding and
//! saving the files is done in `store.rs`.

use cwk_domain::failure::{Result, fail};
use cwk_domain::names::ResourceId;
use cwk_domain::resource::Resource;

use serde_json::{Map, json};

use crate::fenced::{Fields, indented};

/// Return the text of the file of a resource.
pub fn write(resource: &Resource) -> String {
    let mut fields = Map::new();
    fields.insert("id".to_string(), json!(resource.id.to_string()));
    fields.insert("capacity".to_string(), json!(resource.capacity));
    if !resource.description.is_empty() {
        fields.insert("description".to_string(), json!(resource.description));
    }
    format!("{}\n", indented(fields))
}

/// Return the resource that a file holds.
pub fn read(text: &str) -> Result<Resource> {
    let fields = Fields::from_json(text, "a declaration")?;
    let id = ResourceId::new(fields.text("id")?)?;
    let capacity = fields.count("capacity")?;
    if capacity < 1 {
        return fail(format!("the capacity of {id} has to be at least 1"));
    }
    let description =
        fields.optional_text("description")?.unwrap_or_default().to_string();
    Ok(Resource { id, capacity, description, is_of_machine: false })
}
