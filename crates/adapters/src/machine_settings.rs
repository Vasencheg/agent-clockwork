//! What all projects on the machine share: the slots, and resources such as a bench.
//!
//! It stands in the settings of the machine only.

use std::env;

use cwk_domain::failure::{Failure, Result, fail};
use cwk_domain::names::ResourceId;
use cwk_domain::resource::{Resource, ResourceMap};
use cwk_domain::variables;

use crate::settings_file::{
    as_table, count, machine_folder, read_machine, table, text,
};

const RESOURCE_KEYS: [&str; 2] = ["capacity", "description"];

/// Return how many slots all projects have together, or `None` without a limit.
pub fn machine_slots() -> Result<Option<u64>> {
    check_machine_folder()?;
    match table(&read_machine()?, "machine", Some(&["slots"]))? {
        None => Ok(None),
        Some(section) => count(section, "slots", "machine"),
    }
}

/// Return what all projects on the machine share.
pub fn machine_resources() -> Result<ResourceMap> {
    check_machine_folder()?;
    let mut resources = ResourceMap::new();
    let machine = read_machine()?;
    let Some(section) = table(&machine, "resources", None)? else {
        return Ok(resources);
    };
    for (name, declared) in section {
        let path = format!("resources.{name}");
        let declared = as_table(declared, &path, Some(&RESOURCE_KEYS))?;
        let id = ResourceId::new(name).map_err(|failure| {
            Failure::new(format!("`resources` in settings: {failure}"))
        })?;
        let capacity = count(declared, "capacity", &path)?.unwrap_or(1);
        let description = text(declared, "description", &path)?;
        let description = description.unwrap_or_default().trim().to_string();
        resources.insert(
            id.clone(),
            Resource { id, capacity, description, is_of_machine: true },
        );
    }
    Ok(resources)
}

/// Refuse if the folder that this agent was given cannot be reached from here.
fn check_machine_folder() -> Result<()> {
    let folder = machine_folder()?;
    if env::var_os(variables::MACHINE).is_none_or(|folder| folder.is_empty())
        || folder.is_dir()
    {
        return Ok(());
    }
    fail(format!(
        "the machine folder {} cannot be reached from here, so it is not known what the \
         projects share. Make it visible where agents run.",
        folder.display()
    ))
}
