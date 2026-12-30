//! How an agent is doing, as the program that holds its terminal says. A state that
//! cannot be observed has its own name, so that silence is not taken for work.

use std::collections::BTreeMap;

use crate::names::TaskId;

/// What a blocked agent waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockReason {
    Permission,
    Question,
    SignIn,
}

/// The state of one agent. `turn` counts the turns it has finished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentStatus {
    /// Its program comes up, and the first turn has not begun.
    Starting,
    Working {
        turn: u64,
    },
    /// It ended its turn and waits for input.
    Idle {
        turn: u64,
    },
    /// It stands at a dialog.
    Blocked {
        turn: u64,
        reason: Option<BlockReason>,
    },
    /// It stopped on an error, and its terminal is still open.
    Faulted {
        turn: u64,
    },
    /// Its program ended.
    Exited {
        reason: String,
        code: Option<i64>,
    },
    /// There is no agent under that name.
    NotStarted,
    /// It runs and has not reported a state.
    Unreported {
        because: String,
    },
    /// This host does not follow what it starts.
    Untracked {
        because: String,
    },
    /// The host gave no answer that can be read.
    Unreachable {
        because: String,
    },
}

impl AgentStatus {
    /// Return whether it ended its turn and can be told something.
    pub fn is_idle(&self) -> bool {
        matches!(self, AgentStatus::Idle { .. })
    }

    /// Return whether it has a turn now or is about to.
    pub fn is_busy(&self) -> bool {
        matches!(self, AgentStatus::Starting | AgentStatus::Working { .. })
    }

    /// Return whether it is busy or stands at a dialog in the middle of its turn.
    pub fn is_in_turn(&self) -> bool {
        self.is_busy() || matches!(self, AgentStatus::Blocked { .. })
    }

    /// Return whether it is known that no agent runs.
    pub fn is_gone(&self) -> bool {
        matches!(self, AgentStatus::Exited { .. } | AgentStatus::NotStarted)
    }

    /// Return whether it is known that no turn goes on: the agent waits for a message, or
    /// none runs.
    pub fn is_at_rest(&self) -> bool {
        self.is_idle() || self.is_gone()
    }

    /// Return whether there is no agent that could be told something.
    pub fn is_absent(&self) -> bool {
        self.is_gone() || matches!(self, AgentStatus::Untracked { .. })
    }
}

/// The agents that were asked about, by their task.
pub type AgentStatuses = BTreeMap<TaskId, AgentStatus>;
