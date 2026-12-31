//! Which agent program each role gets, and whether it can be started here. The settings
//! name the program, and the host says which it can run.

use std::path::Path;

use cwk_adapters::host::Host;
use cwk_adapters::role_setups::RoleSetups;
use cwk_adapters::settings::Settings;
use cwk_adapters::{providers, roles};
use cwk_domain::conversation::Provider;
use cwk_domain::failure::Result;
use cwk_domain::names::RoleName;
use cwk_domain::setup::Setup;

/// The agent programs, and the host that runs them.
pub struct AgentPrograms {
    /// Each program, and whether the host finds it.
    pub programs: Vec<(Provider, bool)>,
    pub setups: Vec<(RoleName, Setup)>,
    pub host: &'static dyn Host,
    /// Whether the host itself is on this machine.
    pub has_host: bool,
}

impl AgentPrograms {
    /// Ask the host, and read the settings of every role.
    pub fn read(root: &Path) -> Result<AgentPrograms> {
        let host = Settings::read(root)?.host;
        let programs = Provider::ALL.map(|provider| {
            let path = host.find_program(providers::binary(provider));
            (provider, path.is_some())
        });
        let setups = RoleSetups::read(root)?;
        let roles = roles::read(root)?.into_keys();
        Ok(AgentPrograms {
            programs: programs.to_vec(),
            setups: roles
                .map(|role| (role.clone(), setups.of(&role).clone()))
                .collect(),
            host,
            has_host: host.is_installed(),
        })
    }
}

/// Return the agent that a role gets.
pub fn setup_of(root: &Path, role: &RoleName) -> Result<Setup> {
    Ok(RoleSetups::read(root)?.of(role).clone())
}
