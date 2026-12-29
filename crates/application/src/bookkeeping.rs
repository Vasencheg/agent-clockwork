//! Write down what happened, and keep the board as it is now in git.
//!
//! Every change of the board comes through here after it was saved. If git fails, the
//! change stays: why is shown with the board, and the next change is committed together
//! with this one.

use std::path::Path;

use cwk_adapters::{board_history, journal};
use cwk_domain::change::Change;
use cwk_domain::event::Event;
use cwk_domain::failure::Result;
use cwk_domain::stage::Stage;

/// Write events in the journal, and commit the board. `typed_at` is the terminal of the
/// agent that did it.
pub fn write_down(root: &Path, events: &[Event], typed_at: Option<&str>) -> Result<()> {
    if events.is_empty() {
        return Ok(());
    }
    journal::append(root, events, typed_at)?;
    commit(root, &journal::headline(events))
}

/// Write down a change that was saved. Some have no event: a new task says itself who
/// made it and when.
pub fn write_down_change(
    root: &Path,
    change: &Change,
    typed_at: Option<&str>,
) -> Result<()> {
    if !change.events.is_empty() {
        return write_down(root, &change.events, typed_at);
    }
    let tasks = change.tasks.iter().map(|task| {
        let is_new = task.stage == Stage::New && !task.has_had_agent();
        format!("{}: {}", task.id, if is_new { "planned" } else { "changed" })
    });
    let resources = change.resources.iter().map(|resource| resource.id.to_string());
    let changed: Vec<String> = tasks.chain(resources).collect();
    if changed.is_empty() { Ok(()) } else { commit(root, &changed.join(", ")) }
}

fn commit(root: &Path, message: &str) -> Result<()> {
    if !board_history::is_kept(root) {
        return Ok(());
    }
    board_history::record_outcome(root, board_history::save(root, message))
}
