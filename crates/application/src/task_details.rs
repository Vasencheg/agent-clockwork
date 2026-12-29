//! One task with everything that is kept about it, for `cwk task show`. An agent sees
//! the same with `cwk ipc task show`.

use std::path::{Path, PathBuf};

use cwk_adapters::evidence::{self, EvidenceFile};
use cwk_adapters::journal::Journal;
use cwk_adapters::settings::Settings;
use cwk_adapters::{store, worktrees};
use cwk_domain::agent_status::AgentStatus;
use cwk_domain::board::Board;
use cwk_domain::branch_blocker::BranchBlocker;
use cwk_domain::failure::{Failure, Result};
use cwk_domain::names::TaskId;
use cwk_domain::proposal::Proposal;
use cwk_domain::readiness::Readiness;
use cwk_domain::resource::ResourceMap;
use cwk_domain::stage::Stage;
use cwk_domain::task::Task;

use crate::branch_checker::{BranchChecker, may_be_held};
use crate::folders::Folders;
use crate::overview::or_default;
use crate::resources::with_shared;

/// A task, and what the board, git and the host say about it.
pub struct TaskDetails {
    pub task: Task,
    pub board: Board,
    pub readiness: Readiness,
    /// What holds it up because of its branch.
    pub blocker: Option<BranchBlocker>,
    /// Where its branch is open, so that the work can be seen.
    pub folder: Option<PathBuf>,
    pub evidence: Vec<EvidenceFile>,
    /// The proposals that came up on it or beneath it.
    pub proposals: Vec<Proposal>,
    /// How its agent does, while the task is in progress.
    pub agent: Option<AgentStatus>,
    /// What a task on this board can take.
    pub resources: ResourceMap,
    /// The report of the last handover.
    pub report: String,
    /// What could not be read. The parts it belongs to are empty.
    pub errors: Vec<Failure>,
}

impl TaskDetails {
    /// Read one task.
    pub fn read(root: &Path, id: &TaskId) -> Result<TaskDetails> {
        let board = store::board(root)?;
        let task = board.find(id)?;
        let mut errors = Vec::new();
        let journal = Journal::read(root).map(|journal| journal.last_report(id));
        let proposals = or_default(store::proposals(root), &mut errors);
        Ok(TaskDetails {
            readiness: board.readiness(task),
            blocker: or_default(blocker_of(root, task, &board), &mut errors),
            folder: or_default(folder_of(root, task, &board), &mut errors),
            evidence: or_default(evidence::files_of(root, id), &mut errors),
            proposals: board.proposals_under(id, &proposals),
            agent: or_default(agent_of(root, task), &mut errors),
            resources: or_default(
                store::resources(root).and_then(with_shared),
                &mut errors,
            ),
            report: or_default(journal, &mut errors),
            errors,
            task: task.clone(),
            board,
        })
    }
}

fn blocker_of(
    root: &Path,
    task: &Task,
    board: &Board,
) -> Result<Option<BranchBlocker>> {
    if !may_be_held(task, board) {
        return Ok(None);
    }
    let settings = Settings::read(root)?;
    let project = worktrees::project_of(root)?;
    let checker = BranchChecker { project: &project, base: settings.base()? };
    Ok(checker.blocker_of(task, board))
}

fn folder_of(root: &Path, task: &Task, board: &Board) -> Result<Option<PathBuf>> {
    let folders = Folders::find(worktrees::project_of(root)?)?;
    Ok(folders
        .checkout_with_branch_of(task, board)
        .map(|checkout| checkout.folder.clone()))
}

fn agent_of(root: &Path, task: &Task) -> Result<Option<AgentStatus>> {
    if task.stage != Stage::InProgress {
        return Ok(None);
    }
    let host = Settings::read(root)?.host;
    Ok(Some(host.status_of(&task.id.to_string(), root)))
}
