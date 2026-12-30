//! Decide when the person hears of a fault of the motor: once, and only if it lasts.
//! What the motor tells about the work goes through `notifier.rs`.

use std::collections::{BTreeMap, BTreeSet};

use cwk_domain::failure::{Failure, Result};
use cwk_domain::motor::MotorFault;

/// What the person was told of the faults in the rounds so far.
#[derive(Default)]
pub struct FaultNotices {
    failed_rounds_in_row: u64,
    /// The fault of the rounds that the person knows of.
    known_fault: Option<MotorFault>,
    /// The agents that could not be ended in the round before.
    left_before: BTreeSet<String>,
    left_told: BTreeSet<String>,
}

impl FaultNotices {
    /// Take note of a round, and send what has to be told now. `fault` is why the round
    /// or a part of it failed. `still_running` is `None` if the round did not come as far
    /// as to look. Return the notices that were not sent: they are sent after the next
    /// round.
    pub fn after_round(
        &mut self,
        fault: Option<(MotorFault, Failure)>,
        still_running: Option<&BTreeMap<String, Failure>>,
        send: impl Fn(MotorFault, &Failure) -> Result<()>,
    ) -> Vec<Failure> {
        let mut unsent = Vec::new();
        match fault {
            Some((fault, failure)) => {
                self.failed_rounds_in_row += 1;
                let is_known = self.known_fault == Some(fault)
                    // It includes that a part fails.
                    || self.known_fault == Some(MotorFault::NoRound);
                // One failure may pass by itself.
                if self.failed_rounds_in_row > 1 && !is_known {
                    match send(fault, &failure) {
                        Ok(()) => self.known_fault = Some(fault),
                        Err(failure) => unsent.push(failure),
                    }
                }
            }
            None => (self.failed_rounds_in_row, self.known_fault) = (0, None),
        }
        let Some(still_running) = still_running else {
            return unsent;
        };
        self.left_told.retain(|agent| still_running.contains_key(agent));
        for (agent, failure) in still_running {
            if self.left_before.contains(agent) && !self.left_told.contains(agent) {
                match send(MotorFault::AgentLeft, failure) {
                    Ok(()) => {
                        self.left_told.insert(agent.clone());
                    }
                    Err(failure) => unsent.push(failure),
                }
            }
        }
        self.left_before = still_running.keys().cloned().collect();
        unsent
    }
}
