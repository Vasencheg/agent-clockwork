//! Declare something there is only a few of, take it back, and let the person hold it.
//!
//! What all projects of the machine share is declared in its settings and not here.

use cwk_domain::actor::Actor;
use cwk_domain::board::Board;
use cwk_domain::change::Change;
use cwk_domain::event::Event;
use cwk_domain::failure::{Failure, Remedy, Result, fail};
use cwk_domain::names::{ResourceId, TaskId};
use cwk_domain::resource::{ExternalUsage, Holder, Resource, ResourceMap, as_list};

use crate::{Situation, joined};

/// Where the person declares what all projects share.
const SETTINGS: &str = "~/.config/agent-clockwork/settings.toml";

/// Declare a resource, or change what is declared. What is `None` stays as it was, and
/// a new resource is there once.
pub fn declare(
    id: &ResourceId,
    capacity: Option<i64>,
    description: Option<&str>,
    situation: &Situation,
) -> Result<Change> {
    situation.actor.check_may_plan(situation.roles)?;
    let before = situation.resources.get(id);
    if before.is_some_and(|resource| resource.is_of_machine) {
        return belongs_to_machine(id);
    }
    let capacity = match capacity {
        None => before.map_or(1, |resource| resource.capacity),
        Some(number) => match u64::try_from(number) {
            Ok(number) if number >= 1 => number,
            _ => {
                return fail(format!(
                    "{id} cannot have a capacity of {number}. To remove it, undeclare \
                     it."
                ));
            }
        },
    };
    let holding = situation.board.tasks_holding(id);
    if capacity < holding.len() as u64 {
        return fail(format!(
            "{id} is held by {}, so its capacity cannot be {capacity}. Wait for them, \
             or abandon them.",
            joined(&holding)
        ));
    }
    let known = before.map(|resource| resource.description.as_str());
    let resource = Resource {
        id: id.clone(),
        capacity,
        description: description.or(known).unwrap_or_default().to_string(),
        is_of_machine: false,
    };
    let event = Event::ResourceDeclared { resource: id.clone(), capacity };
    Ok(Change { resources: vec![resource], events: vec![event], ..Change::default() })
}

/// Take a declaration back. `own` is what this board declares, `shared` what the
/// machine does. A task keeps the names of what it took, so a resource that a task
/// names stays, unless the machine declares the same name: that is the one the tasks
/// take.
pub fn undeclare(
    id: &ResourceId,
    own: &ResourceMap,
    shared: &ResourceMap,
    situation: &Situation,
) -> Result<Change> {
    situation.actor.check_may_plan(situation.roles)?;
    if !own.contains_key(id) {
        if shared.contains_key(id) {
            return belongs_to_machine(id);
        }
        let because = format!("{id} is not declared, so there is nothing to remove.");
        return Err(Failure::new(because).with(Remedy::ListResources));
    }
    let naming = situation.board.tasks().filter(|task| task.resources.contains(id));
    let naming: Vec<&TaskId> = naming.map(|task| &task.id).collect();
    if !naming.is_empty() && !shared.contains_key(id) {
        return fail(format!(
            "{id} is named by {}, and a task keeps its resources after it is finished. \
             A resource that a task names stays declared.",
            joined(&naming)
        ));
    }
    let event = Event::ResourceUndeclared { resource: id.clone() };
    Ok(Change {
        undeclared: vec![id.clone()],
        events: vec![event],
        ..Change::default()
    })
}

fn belongs_to_machine<T>(id: &ResourceId) -> Result<T> {
    fail(format!(
        "{id} is shared by all projects on this machine. The person changes it in \
         {SETTINGS}."
    ))
}

/// Refuse to give the person one of a resource, unless one is free.
pub fn check_hold(
    id: &ResourceId,
    actor: &Actor,
    board: &Board,
    declared: &ResourceMap,
    external_usage: &ExternalUsage,
) -> Result<()> {
    check_is_person(actor)?;
    let Some(resource) = declared.get(id) else {
        let because = format!("{id} is not declared, on this board or in {SETTINGS}.");
        return Err(Failure::new(because).with(Remedy::DeclareResource(id.clone())));
    };
    let release = Remedy::ReleaseResource(id.clone());
    let holders = board.holders(id, external_usage);
    if holders.iter().any(|holder| matches!(holder, Holder::Person(_))) {
        return Err(Failure::new(format!("you hold {id} already.")).with(release));
    }
    if board.free_capacity(resource, external_usage) > 0 {
        return Ok(());
    }
    let because = format!("{id} is held by {}.", as_list(&holders));
    if holders.iter().any(Holder::is_freed_by_person) {
        return Err(Failure::new(because).with(release));
    }
    fail(format!("{because} Wait until the work is handed over, or abandon it there."))
}

/// Refuse to free a resource that the person does not hold. One that a task holds is
/// freed too if the project of the task is gone. It need not be declared any more.
pub fn check_release(id: &ResourceId, actor: &Actor, holders: &[Holder]) -> Result<()> {
    check_is_person(actor)?;
    if holders.iter().any(Holder::is_freed_by_person) {
        return Ok(());
    }
    if holders.is_empty() {
        return fail(format!("you do not hold {id}, so there is nothing to release."));
    }
    fail(format!(
        "{id} is held by {}, not by you. It is free when that work is handed over.",
        as_list(holders)
    ))
}

fn check_is_person(actor: &Actor) -> Result<()> {
    match actor {
        Actor::Person(_) => Ok(()),
        Actor::Agent(_) => fail(
            "only the person holds a resource by hand. A task gets what it was created \
             with.",
        ),
    }
}
