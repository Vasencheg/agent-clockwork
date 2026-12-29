//! What starts work on the board now. Only one of them may run at a time. The queue
//! counts with its slots.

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
