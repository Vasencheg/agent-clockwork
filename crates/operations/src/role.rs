//! Take roles from outside onto a board. Such a role tells agents what to do while no one
//! watches them, so only the person takes one.

use std::collections::BTreeSet;

use cwk_domain::actor::Actor;
use cwk_domain::failure::{Failure, Remedy, Result, fail};
use cwk_domain::names::RoleName;
use cwk_domain::role::{RoleCheck, RoleMap};
use cwk_domain::role_offer::{RoleInstallation, RoleOffer};

/// Refuse to take roles from outside for an agent.
pub fn check_may_install(actor: &Actor) -> Result<()> {
    match actor {
        Actor::Person(_) => Ok(()),
        Actor::Agent(role) => fail(format!(
            "{role} is an agent, and only the person takes roles from outside."
        )),
    }
}

/// Return the offered role with that name, or all if none is named. All have to be in one
/// folder: roles in one belong together, and those in several do not.
pub fn choose(
    mut offers: Vec<RoleOffer>,
    name: Option<&RoleName>,
) -> Result<Vec<RoleOffer>> {
    let offered: Vec<String> =
        offers.iter().map(|offer| offer.role.name.to_string()).collect();
    if let Some(name) = name {
        offers.retain(|offer| offer.role.name == *name);
        if offers.is_empty() {
            return fail(format!(
                "there is no role {name} there. It has: {}.",
                offered.join(", ")
            ));
        }
    }
    let folders: BTreeSet<&str> =
        offers.iter().map(|offer| offer.folder.as_str()).collect();
    if folders.len() > 1 {
        let folders: Vec<&str> = folders
            .into_iter()
            .map(|folder| if folder.is_empty() { "its top" } else { folder })
            .collect();
        let because =
            format!("there are roles in several folders: {}.", folders.join(", "));
        return Err(Failure::new(because).with(Remedy::ChooseRoles));
    }
    let mut names = BTreeSet::new();
    match offers.iter().find(|offer| !names.insert(&offer.role.name)) {
        Some(offer) => {
            fail(format!("two files there describe the role {}.", offer.role.name))
        }
        None => Ok(offers),
    }
}

/// Decide what a board takes of the offered roles: all of them or none. `checks` are of
/// the same roles, and `roles` those that count on the board now.
pub fn install(
    offers: Vec<RoleOffer>,
    checks: Vec<RoleCheck>,
    roles: &RoleMap,
    may_replace: bool,
    actor: &Actor,
) -> Result<RoleInstallation> {
    check_may_install(actor)?;
    let mut installation = RoleInstallation::default();
    for check in checks {
        check.check_usable()?;
        installation.warnings.extend(check.warnings);
    }
    let mut different = Vec::new();
    for offer in offers {
        let name = &offer.role.name;
        match roles.get(name) {
            Some(role) if *role == offer.role => {
                installation.unchanged.push(name.clone());
                continue;
            }
            Some(_) => different.push(name.to_string()),
            None => {}
        }
        installation.taken.push(offer);
    }
    if !different.is_empty() && !may_replace {
        let because = format!(
            "this board has a role with this name already, and it is not the same: {}.",
            different.join(", ")
        );
        return Err(Failure::new(because).with(Remedy::ReplaceRoles));
    }
    Ok(installation)
}
