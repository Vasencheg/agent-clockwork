//! What a task on a board can take, who holds it, and what the person takes for
//! themselves.
//!
//! What this board declares is written down on the board; what all projects share, in
//! the folder of the machine. The person need not know which of the two it is.

use std::collections::BTreeSet;
use std::path::Path;

use cwk_adapters::machine_settings;
use cwk_adapters::settings::Settings;
use cwk_adapters::{reserved_resources, store, worktrees};
use cwk_domain::actor::Actor;
use cwk_domain::board::Board;
use cwk_domain::failure::Result;
use cwk_domain::names::ResourceId;
use cwk_domain::resource::{ExternalUsage, Holder, ResourceMap};
use cwk_operations::resource;

use crate::agent_monitor::{live_agents, waiting_for_news};
use crate::machine::Machine;

/// Add what the machine declares to the resources of a board. Where both name the same,
/// that of the machine counts.
pub fn with_shared(mut own: ResourceMap) -> Result<ResourceMap> {
    own.extend(machine_settings::machine_resources()?);
    Ok(own)
}

/// What there is only a few of, and who has it now.
pub struct ResourceUse {
    pub declared: ResourceMap,
    pub board: Board,
    pub external_usage: ExternalUsage,
    /// Those that this board declares too, which has no effect.
    pub overridden: BTreeSet<ResourceId>,
}

impl ResourceUse {
    /// Read what is declared, and who holds it.
    pub fn read(root: &Path) -> Result<ResourceUse> {
        let own = store::resources(root)?;
        let shared = machine_settings::machine_resources()?;
        let overridden = own.keys().filter(|name| shared.contains_key(*name));
        let host = Settings::read(root)?.host;
        let tasks = store::board(root)?;
        let agents = live_agents(&tasks, &|name| host.status_of(name, root));
        Ok(ResourceUse {
            overridden: overridden.cloned().collect(),
            declared: with_shared(own)?,
            board: tasks.with_live_tasks(&agents),
            external_usage: Machine { root }.external_usage()?,
        })
    }
}

/// Take a resource for the person, until it is released.
pub fn hold(root: &Path, name: &ResourceId, actor: &Actor, note: &str) -> Result<()> {
    if machine_settings::machine_resources()?.contains_key(name) {
        return Machine { root }.hold(name, actor, note);
    }
    // The lock of every start here: a task must not take it at the same moment.
    let _lock = worktrees::project_of(root)?.lock()?;
    let mut held = reserved_resources::read(root)?;
    let mut usage = ExternalUsage::default();
    let person = held.get(name).cloned().map(Holder::Person);
    // The claims know of answered tasks too, whose agents still work.
    let claims = claims_of(root)?.into_iter();
    let tasks = claims
        .filter(|claim| claim.resources.contains(name))
        .map(|claim| Holder::Task { task: claim.task, project: None, is_lost: false });
    usage.holders.insert(name.clone(), person.into_iter().chain(tasks).collect());
    let declared = with_shared(store::resources(root)?)?;
    resource::check_hold(name, actor, &Board::default(), &declared, &usage)?;
    held.insert(name.clone(), note.to_string());
    reserved_resources::write(root, &held)
}

fn claims_of(root: &Path) -> Result<Vec<cwk_domain::resource::Claim>> {
    let host = Settings::read(root)?.host;
    let tasks = store::board(root)?;
    let agents = live_agents(&tasks, &|name| host.status_of(name, root));
    let returning = waiting_for_news(root, &tasks, host)?;
    // Which paused tasks gave up their slot makes no difference to the resources.
    Ok(tasks.with_live_tasks(&agents).claims(&BTreeSet::new(), &returning))
}

/// Free a resource, wherever it is written down. It is in both places if it was
/// declared for the machine only later.
pub fn release(root: &Path, name: &ResourceId, actor: &Actor) -> Result<()> {
    let is_held_here = release_here(root, name, actor)?;
    let machine = Machine { root };
    if !is_held_here || machine.is_held_by_person(name)? {
        return machine.release(name, actor);
    }
    Ok(())
}

/// Free it on this board. Return whether the person held it here.
fn release_here(root: &Path, name: &ResourceId, actor: &Actor) -> Result<bool> {
    let _lock = worktrees::project_of(root)?.lock()?;
    let mut held = reserved_resources::read(root)?;
    let Some(note) = held.remove(name) else {
        return Ok(false);
    };
    resource::check_release(name, actor, &[Holder::Person(note)])?;
    reserved_resources::write(root, &held)?;
    Ok(true)
}
