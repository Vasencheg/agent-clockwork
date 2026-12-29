//! What the prompt for an agent is written from, on a task and in the room. The text
//! itself is put together in `cli/src/prompt_writer.rs`.

use std::path::Path;

use cwk_adapters::{roles, store};
use cwk_domain::board::Board;
use cwk_domain::failure::{Failure, Result};
use cwk_domain::names::{RoleName, TaskId};
use cwk_domain::resource::ResourceMap;
use cwk_domain::role::Role;
use cwk_domain::room::Room;
use cwk_domain::task::Task;

use crate::resources::with_shared;

/// A task with all that its prompt tells about it.
pub struct TaskSources {
    pub task: Task,
    pub role: Role,
    pub board: Board,
    /// What a task on this board can take.
    pub resources: ResourceMap,
}

impl TaskSources {
    /// Read them for one task.
    pub fn read(root: &Path, id: &TaskId) -> Result<TaskSources> {
        let board = store::board(root)?;
        let task = board.find(id)?.clone();
        let role = role_of(root, &task.role, &format!("{id} is owed by"))?;
        let resources = with_shared(store::resources(root)?)?;
        Ok(TaskSources { task, role, board, resources })
    }
}

/// What the prompt for the agent in the room is written from.
pub struct RoomSources {
    pub role: Role,
    /// What a task on this board can take.
    pub resources: ResourceMap,
}

impl RoomSources {
    /// Read them for the room.
    pub fn read(root: &Path, room: &Room) -> Result<RoomSources> {
        let role = role_of(root, &room.role, "the room belongs to")?;
        let resources = with_shared(store::resources(root)?)?;
        Ok(RoomSources { role, resources })
    }
}

/// Return a role, or say that it is missing where `context` names it.
fn role_of(root: &Path, name: &RoleName, context: &str) -> Result<Role> {
    let mut roles = roles::read(root)?;
    roles.remove(name).ok_or_else(|| {
        let names: Vec<String> = roles.keys().map(ToString::to_string).collect();
        Failure::new(format!(
            "{context} {name}, and there is no such role on this board. It has: {}.",
            names.join(", ")
        ))
    })
}
