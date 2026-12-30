//! End agents that go on although their terminal is closed.
//!
//! Such an agent cannot be reached, and it may still change files. So it is ended
//! before another one takes its place, and the journal names it.

use std::collections::BTreeMap;
use std::path::Path;

use crate::bookkeeping;

use cwk_adapters::host::Host;
use cwk_adapters::running_agents;
use cwk_domain::agent_status::AgentStatus;
use cwk_domain::event::Event;
use cwk_domain::failure::{Failure, Result, fail};

/// End the agent of a task or of the room if it has no terminal any more. One whose
/// terminal is open, or cannot be asked for, is left alone.
pub fn end(root: &Path, host: &'static dyn Host, agent: &str) -> Result<()> {
    if running_agents::is_there(root, agent) {
        return end_without_terminal(root, host, agent);
    }
    Ok(())
}

/// End all such agents of a board. Return those that go on, and why.
pub fn end_all(root: &Path, host: &'static dyn Host) -> BTreeMap<String, Failure> {
    let end = |agent: String| {
        let failure = end_without_terminal(root, host, &agent).err()?;
        Some((agent, failure))
    };
    running_agents::all(root).into_iter().filter_map(end).collect()
}

fn end_without_terminal(
    root: &Path,
    host: &'static dyn Host,
    agent: &str,
) -> Result<()> {
    match host.status_of(agent, root) {
        AgentStatus::Exited { .. } | AgentStatus::NotStarted => {}
        _ => return Ok(()),
    }
    if let Err(failure) = host.stop(agent, root) {
        return fail(format!(
            "the agent on {agent} runs on without a terminal and could not be ended: \
             {failure}. End it by hand."
        ));
    }
    let event = Event::AgentLeftRunning { agent: agent.to_string() };
    bookkeeping::write_down(root, &[event], None)
}
