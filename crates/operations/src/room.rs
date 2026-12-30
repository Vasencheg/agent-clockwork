//! Decide which role gets the planning room.
//!
//! The person opens it, its role has to plan, and a board has only one.

use cwk_domain::actor::Actor;
use cwk_domain::failure::{Failure, Remedy, Result, fail};
use cwk_domain::names::{RoleName, RoomId};
use cwk_domain::role::RoleMap;
use cwk_domain::room::Room;

/// Return the room to open. `asked` is needed where several roles plan, or where the
/// role of the room was removed. A room that is not there yet gets the ID `new`. With
/// `is_fresh` its last conversation is not gone on with.
pub fn open(
    room: Option<Room>,
    actor: &Actor,
    asked: Option<&RoleName>,
    is_fresh: bool,
    roles: &RoleMap,
    new: RoomId,
) -> Result<Room> {
    if let Actor::Agent(role) = actor {
        return fail(format!(
            "{role} is an agent, and only a person may open the room. Ask them on your \
             task."
        ));
    }
    let Some(room) = room else {
        return Ok(Room { id: new, role: planner(asked, roles)?, conversation: None });
    };
    let role = check_role(&room, roles);
    match asked {
        Some(_) if role.is_err() => {
            Ok(Room { role: planner(asked, roles)?, conversation: None, ..room })
        }
        Some(asked) if *asked != room.role => {
            let because =
                format!("the room belongs to {}, and a board has only one.", room.role);
            Err(Failure::new(because).with(Remedy::OpenRoom))
        }
        _ => {
            role?;
            let conversation = room.conversation.filter(|_| !is_fresh);
            Ok(Room { conversation, ..room })
        }
    }
}

/// Refuse if the role of the room does not plan any more, or is gone.
pub fn check_role(room: &Room, roles: &RoleMap) -> Result<()> {
    if roles.get(&room.role).is_some_and(|role| role.plans) {
        return Ok(());
    }
    let because = format!(
        "the room belongs to {}, and that role does not plan on this board any more.",
        room.role
    );
    Err(Failure::new(because).with(Remedy::ChooseRoomRole))
}

/// Return the role for a new room: the one that is asked for, or the only one that
/// plans.
fn planner(asked: Option<&RoleName>, roles: &RoleMap) -> Result<RoleName> {
    let planning = roles.values().filter(|role| role.plans).map(|role| &role.name);
    let mut planning: Vec<&RoleName> = planning.collect();
    planning.sort();
    let named: Vec<String> = planning.iter().map(ToString::to_string).collect();
    let named = named.join(", ");
    if let Some(asked) = asked {
        if planning.contains(&asked) {
            return Ok(asked.clone());
        }
        let named = if named.is_empty() { "no role" } else { &named };
        return fail(format!(
            "{asked} does not plan here, and only a planning role can have the room: \
             {named}."
        ));
    }
    match planning[..] {
        [role] => Ok(role.clone()),
        [] => fail("0 roles plan on this board, so the room has no one to work in it."),
        _ => {
            let because =
                format!("{} roles plan on this board: {named}.", planning.len());
            Err(Failure::new(because).with(Remedy::ChooseRoomRole))
        }
    }
}
