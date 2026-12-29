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
use cwk_domain::failure::Result;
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
    /// Return what happened, which is in the journal by then.
    pub fn carry_out(&self, before: &Board, saved: &[Task]) -> Result<Vec<Event>> {
        // A new task has no agent yet.
        let pairs = saved.iter().filter_map(|task| Some((before.get(&task.id)?, task)));
        let changed: Vec<(&Task, &Task)> = pairs.collect();
        if changed.is_empty() {
            return Ok(Vec::new());
        }
        let has_ended_agents = self.end_finished_agents(&changed);
        delivery_log::update_told_calls(self.root, &[], |record| {
            changed.iter().any(|(before, after)| is_record_ended(record, before, after))
        })?;
        let board = store::board(self.root)?;
        let updates = AgentUpdates {
            root: self.root,
            settings: self.settings,
            board: &board,
            caller: self.caller,
        };
        let mut events = updates.announce(&changed)?;
        if has_ended_agents {
            events.extend(self.clean_up(&board));
        }
        Ok(events)
    }

    /// End the agents of tasks that were accepted or abandoned. Return whether there
    /// was such a task.
    fn end_finished_agents(&self, changed: &[(&Task, &Task)]) -> bool {
        let mut has_ended = false;
        for (before, after) in changed {
            if before.stage != after.stage && after.stage.is_accepted_or_dropped() {
                // This fails only for a program that the system itself cannot end.
                let _ = self.settings.host.stop(&after.id.to_string(), self.root);
                has_ended = true;
            }
        }
        has_ended
    }

    /// Clear away what the work leaves. If that fails, the motor does it later: the
    /// change is saved by now, so a fault here must not look like its failure.
    fn clean_up(&self, board: &Board) -> Vec<Event> {
        let cleaner = BranchCleaner { root: self.root, settings: self.settings, board };
        cleaner.remove_finished().unwrap_or_default()
    }
}
