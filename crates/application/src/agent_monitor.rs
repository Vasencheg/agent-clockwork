//! How the agents on the tasks of a board do now. The host is asked each time and
//! nothing is saved: a saved answer would be wrong as soon as an agent ends.

use std::collections::BTreeSet;
use std::path::Path;

use cwk_adapters::host::Host;
use cwk_adapters::journal::{Journal, News};
use cwk_domain::agent_status::{AgentStatus, AgentStatuses};
use cwk_domain::board::Board;
use cwk_domain::failure::Result;
use cwk_domain::names::TaskId;
use cwk_domain::stage::Stage;

/// Ask how the agents on unfinished tasks do. A task that has not begun, and a goal,
/// are left out unless their agent is at it.
pub fn live_agents(
    tasks: &Board,
    status_of: &impl Fn(&str) -> AgentStatus,
) -> AgentStatuses {
    let mut agents = AgentStatuses::new();
    for task in tasks.tasks().filter(|task| !task.stage.is_terminal()) {
        let agent = status_of(&task.id.to_string());
        let is_in_progress = task.stage == Stage::InProgress;
        let is_shown = if tasks.is_leaf(&task.id) {
            is_in_progress || agent.is_in_turn()
        } else {
            is_in_progress && !agent.is_absent()
        };
        if is_shown {
            agents.insert(task.id.clone(), agent);
        }
    }
    agents
}

/// Return the new tasks whose agent rests and has not heard of an answer or a lifted
/// stop. Work that was sent back is not among them: its agent ended with the handover.
pub fn waiting_for_news(
    root: &Path,
    tasks: &Board,
    host: &'static dyn Host,
) -> Result<BTreeSet<TaskId>> {
    let journal = Journal::read(root)?;
    let is_waiting = |id: &TaskId| {
        let news = journal.untold_news(id, None);
        !news.is_empty()
            && !news.contains(&News::Returned)
            && host.status_of(&id.to_string(), root).is_idle()
    };
    let new = tasks.tasks().filter(|task| task.stage == Stage::New);
    Ok(new.map(|task| task.id.clone()).filter(is_waiting).collect())
}
