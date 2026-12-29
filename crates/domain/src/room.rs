//! The planning room, where the person talks with a planner about the whole project. A
//! board has one room, and it belongs to one role. New tasks of that role are planned
//! there, so the motor starts no other agent on them.

use crate::agent_status::AgentStatus;
use crate::board::Board;
use crate::conversation::Conversation;
use crate::names::{RoleName, RoomId};
use crate::stage::Stage;
use crate::task::Task;

/// The room of a board, and the role it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Room {
    pub id: RoomId,
    pub role: RoleName,
    /// The one that its agent goes on with.
    pub conversation: Option<Conversation>,
}

/// The room, and how its agent does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomStatus {
    pub role: RoleName,
    pub agent: AgentStatus,
}

impl RoomStatus {
    /// Return whether the agent can be told something, or started for it.
    pub fn can_be_told(&self) -> bool {
        match self.agent {
            AgentStatus::Starting
            | AgentStatus::Working { .. }
            | AgentStatus::Idle { .. }
            | AgentStatus::Exited { .. }
            | AgentStatus::NotStarted => true,
            AgentStatus::Blocked { .. }
            | AgentStatus::Faulted { .. }
            | AgentStatus::Unreported { .. }
            | AgentStatus::Untracked { .. }
            | AgentStatus::Unreachable { .. } => false,
        }
    }
}

impl Board {
    /// Return whether the task is new and to be planned in the room of that role. One
    /// that had an agent of its own stays with it.
    pub fn is_planned_in_room(&self, task: &Task, role: &RoleName) -> bool {
        task.role == *role
            && task.stage == Stage::New
            && !task.has_had_agent()
            && self.is_leaf(&task.id)
    }

    /// Return whether the agent in the room of that role is told about the task: work
    /// it has yet to plan, or its goal in progress.
    pub fn is_heard_in_room(&self, task: &Task, role: &RoleName) -> bool {
        let is_goal_in_progress = task.role == *role
            && task.stage == Stage::InProgress
            && !self.is_leaf(&task.id);
        is_goal_in_progress || self.is_planned_in_room(task, role)
    }

    /// Return the roles that can answer a question on the task: those of the goals
    /// above that are in progress, the nearest first, then that of the room. An agent
    /// that is gone counts too, because it is started again for the question.
    pub fn planners_above(
        &self,
        task: &Task,
        room: Option<&RoleName>,
    ) -> Vec<RoleName> {
        let mut goals = self.ancestors(&task.id);
        goals.retain(|goal| goal.stage == Stage::InProgress);
        goals.into_iter().map(|goal| &goal.role).chain(room).cloned().collect()
    }
}
