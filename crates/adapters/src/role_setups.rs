//! Which agent works in each role: the program, the model and the effort.
//!
//! For one role, the board can change a part of what the machine says.

use std::collections::BTreeMap;
use std::path::Path;

use cwk_domain::conversation::Provider;
use cwk_domain::failure::{Failure, Result, fail};
use cwk_domain::names::{ModelName, RoleName};
use cwk_domain::setup::{Effort, Setup};
use toml::Table;

use crate::providers::adapter_of;
use crate::settings_file::{
    as_table, merged, read_board, read_machine, table, text, unknown,
};

const SETUP_KEYS: [&str; 3] = ["agent", "model", "effort"];

/// Which agent each role gets.
#[derive(Debug, Clone)]
pub struct RoleSetups {
    /// That of a role without its own.
    fallback: Setup,
    by_role: BTreeMap<RoleName, Setup>,
}

impl RoleSetups {
    /// Read what the settings say. For one role, the board can change a part of what
    /// the machine says.
    pub fn read(root: &Path) -> Result<RoleSetups> {
        let settings = merged(read_machine()?, read_board(root)?);
        let mut fallback = Setup::default();
        if let Some(section) = table(&settings, "default", Some(&SETUP_KEYS))? {
            fallback = read_setup(section, "default", &fallback)?;
        }
        let mut by_role = BTreeMap::new();
        for (name, section) in table(&settings, "roles", None)?.into_iter().flatten() {
            let path = format!("roles.{name}");
            let section = as_table(section, &path, Some(&SETUP_KEYS))?;
            let role = RoleName::new(name).map_err(|failure| {
                Failure::new(format!("`roles` in settings: {failure}"))
            })?;
            by_role.insert(role, read_setup(section, &path, &fallback)?);
        }
        Ok(RoleSetups { fallback, by_role })
    }

    /// Return the agent of the roles without their own.
    pub fn of_others(&self) -> &Setup {
        &self.fallback
    }

    /// Return the agent of a role.
    pub fn of(&self, role: &RoleName) -> &Setup {
        self.by_role.get(role).unwrap_or(&self.fallback)
    }
}

/// Read one agent. What the section leaves out is as in `base`.
fn read_setup(section: &Table, path: &str, base: &Setup) -> Result<Setup> {
    let mut setup = Setup { is_from_settings: true, ..base.clone() };
    if let Some(word) = text(section, "agent", path)? {
        setup.provider = match Provider::from_text(word) {
            Some(provider) => provider,
            None => {
                let known = Provider::ALL.map(Provider::as_text).join(", ");
                return unknown(&format!("{path}.agent"), word, &known);
            }
        };
    }
    if let Some(name) = text(section, "model", path)? {
        setup.model = Some(ModelName::new(name).map_err(|failure| {
            Failure::new(format!("`{path}.model` in settings: {failure}"))
        })?);
    }
    if let Some(word) = text(section, "effort", path)? {
        let effort = Effort::ALL.into_iter().find(|effort| effort.as_text() == word);
        if effort.is_none() {
            let known = Effort::ALL.map(Effort::as_text).join(", ");
            return unknown(&format!("{path}.effort"), word, &known);
        }
        setup.effort = effort;
    }
    let adapter = adapter_of(setup.provider);
    match setup.model.as_ref().map_or(Ok(()), |model| adapter.check_model(model)) {
        Ok(()) => Ok(setup),
        Err(failure) => fail(format!("`{path}` in settings: {failure}.")),
    }
}
