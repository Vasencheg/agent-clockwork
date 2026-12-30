//! What follows from a change of the board after it is saved.
//!
//! The agents of tasks that are over are ended, those concerned are told, and what the
//! work leaves is cleared away.

use std::path::Path;

use cwk_adapters::settings::Settings;
use cwk_adapters::{delivery_log, store};
use cwk_domain::board::Board;
use cwk_domain::call::is_record_ended;
use cwk_domain::event::Event;
use cwk_domain::failure::{Failure, Result};
use cwk_domain::task::Task;

use crate::agent_updates::AgentUpdates;
use crate::branch_cleaner::BranchCleaner;

/// Carries out what follows from a change.
pub struct Aftermath<'a> {
    pub root: &'a Path,
    pub settings: &'a Settings,
    /// Where the agent works that made the change. It is not told of it.
    pub caller: Option<&'a str>,
}

impl Aftermath<'_> {
    /// Carry it out for the tasks that were saved. `before` is the board as it was.
    /// Return what happened, also what could not be done: the change is saved by now, so
    /// a fault here must not look like its failure, and must not hold up the rest.
    pub fn carry_out(&self, before: &Board, saved: &[Task]) -> Vec<Event> {
        // A new task has no agent yet.
        let pairs = saved.iter().filter_map(|task| Some((before.get(&task.id)?, task)));
        let changed: Vec<(&Task, &Task)> = pairs.collect();
        if changed.is_empty() {
            return Vec::new();
        }
        let (has_ended_agents, mut events) = self.end_finished_agents(&changed);
        let forgotten = delivery_log::update_told_calls(self.root, &[], |record| {
            changed.iter().any(|(before, after)| is_record_ended(record, before, after))
        });
        events.extend(forgotten.err().map(follow_up_failed));
        let board = match store::board(self.root) {
            Ok(board) => board,
            Err(failure) => {
                events.push(follow_up_failed(failure));
                return events;
            }
        };
        let updates = AgentUpdates {
            root: self.root,
            settings: self.settings,
            board: &board,
            caller: self.caller,
        };
        events.extend(done_or_failed(updates.announce(&changed)));
        if has_ended_agents {
            let cleaner = BranchCleaner {
                root: self.root,
                settings: self.settings,
                board: &board,
            };
            events.extend(done_or_failed(cleaner.remove_finished()));
        }
        events
    }

    /// End the agents of tasks that were accepted or abandoned. Return whether there
    /// was such a task, and which agents could not be ended.
    fn end_finished_agents(&self, changed: &[(&Task, &Task)]) -> (bool, Vec<Event>) {
        let (mut has_ended, mut failures) = (false, Vec::new());
        for (before, after) in changed {
            if before.stage != after.stage && after.stage.is_accepted_or_dropped() {
                has_ended = true;
                if let Err(failure) =
                    self.settings.host.stop(&after.id.to_string(), self.root)
                {
                    failures.push(follow_up_failed(Failure::new(format!(
                        "the agent on {} could not be ended: {failure}",
                        after.id
                    ))));
                }
            }
        }
        (has_ended, failures)
    }
}

fn done_or_failed(step: Result<Vec<Event>>) -> Vec<Event> {
    step.unwrap_or_else(|failure| vec![follow_up_failed(failure)])
}

/// Return the event for something that was not done after a change was saved.
pub fn follow_up_failed(failure: Failure) -> Event {
    Event::FollowUpFailed { because: failure.because, remedy: failure.remedy }
}
