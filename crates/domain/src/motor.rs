//! What starts work on the board now. Only one of them may run at a time. The queue
//! counts with its slots. And what can be wrong with the motor itself.

/// The motor, or a single round that is run by hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MotorStatus {
    SingleRound,
    /// `since` is local time in ISO 8601, `interval` the seconds between two rounds.
    Running {
        since: String,
        slots: u64,
        interval: u64,
    },
}

/// What is wrong with the motor itself, and not with one task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotorFault {
    /// It cannot run a round, so nothing starts.
    NoRound,
    /// A step of its rounds fails. The others are done.
    FailedStep,
    /// An agent without a terminal goes on, and could not be ended.
    AgentLeft,
}
