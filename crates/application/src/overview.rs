//! The board as a whole, for `cwk board`. A part that cannot be read is named, and the
//! rest is shown all the same.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use cwk_adapters::git::Checkout;
use cwk_adapters::journal::{Journal, LastMoves};
use cwk_adapters::settings::Settings;
use cwk_adapters::{board_history, knowledge, motor, store};
use cwk_domain::agent_status::AgentStatuses;
use cwk_domain::archive::{Archive, ArchiveKind, BoardFilter};
use cwk_domain::board::Board;
use cwk_domain::branch_blocker::BranchBlocker;
use cwk_domain::call::Call;
use cwk_domain::failure::{Failure, Result};
use cwk_domain::handoff::UnacceptedProducers;
use cwk_domain::motor::MotorStatus;
use cwk_domain::names::{BranchName, TaskId};
use cwk_domain::pause::{FolderState, PausedTask};
use cwk_domain::proposal::{Proposal, ProposalMap, open_proposals};
use cwk_domain::room::RoomStatus;
use cwk_domain::start_plan::StartPlan;
use cwk_domain::task::Task;
use cwk_domain::worktree::OccupiedWorktree;

use crate::live_state::LiveState;
use crate::start_queue::{StartQueue, tasks_keeping_slots};

/// The whole board.
pub struct Overview {
    pub tasks: Board,
    /// The trees with work left on them, without their abandoned parts.
    pub in_work: Board,
    pub finished: Board,
    pub abandoned: Board,
    pub last_moves: LastMoves,
    /// Finished work that is accepted only after other work.
    pub accepted_later: Vec<UnacceptedProducers>,
    pub open_proposals: Vec<Proposal>,
    pub note_count: usize,
    /// Whether each change of the board is kept in git.
    pub is_in_git: bool,
    pub motor: Option<MotorStatus>,
    /// What only git, the settings and the host know, or why it could not be read.
    pub running: Result<RunningState>,
    /// What else could not be read. The parts it belongs to are empty.
    pub errors: Vec<Failure>,
}

/// How the agents do, and what follows from it.
#[derive(Default)]
pub struct RunningState {
    pub agents: AgentStatuses,
    pub calls: Vec<Call>,
    pub room: Option<RoomStatus>,
    pub blockers: BTreeMap<TaskId, BranchBlocker>,
    /// The folder that all agents share, if they do and there is one.
    pub shared_folder: Option<FolderState>,
    /// Tasks in work whose branch is not the one that folder is on.
    pub on_other_branches: Vec<TaskId>,
    /// Tasks in work that have no branch, so their changes cannot be committed.
    pub without_branch: BTreeSet<TaskId>,
    /// The folders for one branch each, and what keeps each of them.
    pub worktrees: Vec<OccupiedWorktree>,
    /// Branches with accepted work whose commits are not in the main one.
    pub accepted_unmerged: Vec<BranchName>,
    /// What the motor starts next. Nothing is in it while none runs.
    pub start_plan: StartPlan,
    /// The tasks that keep their slot while they wait for an answer or are stopped.
    pub paused: Vec<PausedTask>,
}

impl Overview {
    /// Read the board. What cannot be read leaves the rest readable.
    pub fn read(root: &Path) -> Result<Overview> {
        let (tasks, mut errors) = store::readable_board(root)?;
        let unreadable = errors.first().cloned();
        let settings = Settings::read(root);
        if let Err(failure) = &settings
            && !tasks.paused().is_empty()
        {
            errors.push(failure.clone());
        }
        errors.extend(board_history::last_failure(root));
        let last_moves = Journal::read(root).map(|journal| journal.last_moves());
        let last_moves = or_default(last_moves, &mut errors);
        let proposals = store::proposals(root);
        let motor = motor::running(root);
        let running = settings.and_then(|settings| {
            if let Some(failure) = unreadable {
                // Without some of the tasks it would be wrong what waits and starts.
                return Err(failure);
            }
            let proposals = proposals.clone()?;
            let motor = motor.as_ref();
            RunningState::read(root, &tasks, &settings, &proposals, motor, &mut errors)
        });
        let unfinished = tasks.unfinished_trees();
        let abandoned = tasks.filtered(|task| tasks.is_abandoned_tree(task));
        let is_abandoned = |id: &TaskId| abandoned.get(id).is_some();
        Ok(Overview {
            in_work: tasks.filtered(|task| {
                unfinished.contains(&task.id) && !is_abandoned(&task.id)
            }),
            finished: tasks.filtered(|task| {
                !unfinished.contains(&task.id) && !is_abandoned(&task.id)
            }),
            accepted_later: tasks.accepted_later(),
            open_proposals: open_proposals(&or_default(proposals, &mut errors)),
            note_count: or_default(knowledge::count_notes(root), &mut errors),
            motor,
            is_in_git: board_history::is_kept(root),
            last_moves,
            running,
            errors,
            abandoned,
            tasks,
        })
    }

    /// Return what could not be read, each once.
    pub fn failures(&self) -> Vec<&Failure> {
        let mut failures: Vec<&Failure> = self.errors.iter().collect();
        if let Err(failure) = &self.running
            && !failures.contains(&failure)
        {
            failures.push(failure);
        }
        failures
    }

    /// Return the work that came to its end in that way.
    fn ended(&self, kind: ArchiveKind) -> &Board {
        match kind {
            ArchiveKind::Finished => &self.finished,
            ArchiveKind::Abandoned => &self.abandoned,
        }
    }

    /// Return the latest work of each kind that is asked for.
    pub fn archives(&self, filter: &BoardFilter) -> Vec<Archive> {
        let order = &self.last_moves.order;
        let kinds = filter.kinds.iter();
        kinds
            .map(|kind| Archive::latest(*kind, self.ended(*kind), order, filter.latest))
            .collect()
    }

    /// Return how many tasks of each kind are left out.
    pub fn not_shown(&self, filter: &BoardFilter) -> Vec<(ArchiveKind, usize)> {
        let mut counts = Vec::new();
        for kind in ArchiveKind::ALL {
            let count = self.ended(kind).len();
            if count > 0 && !filter.kinds.contains(&kind) {
                counts.push((kind, count));
            }
        }
        counts
    }
}

impl RunningState {
    fn read(
        root: &Path,
        tasks: &Board,
        settings: &Settings,
        proposals: &ProposalMap,
        motor: Option<&MotorStatus>,
        errors: &mut Vec<Failure>,
    ) -> Result<RunningState> {
        let base = settings.base()?;
        let LiveState { agents, room, folders, blockers, calls, .. } =
            LiveState::read(root, tasks, settings, proposals)?;
        let paused = tasks_keeping_slots(tasks, &agents, &folders, settings)?;
        let mut state = RunningState {
            without_branch: without_branch(tasks),
            accepted_unmerged: accepted_unmerged(tasks, &folders.project, base, errors),
            ..RunningState::default()
        };
        if let Some(MotorStatus::Running { slots, .. }) = motor {
            let queue = StartQueue {
                root,
                settings,
                board: tasks,
                agents: &agents,
                folders: &folders,
                blockers: &blockers,
            };
            state.start_plan = or_default(queue.plan(*slots, &paused), errors);
        }
        if settings.has_folder_for_each_branch {
            let agent_of =
                |task: &Task| settings.host.status_of(&task.id.to_string(), root);
            let pool = folders.pool(tasks, base, settings.max_folders()?, agent_of);
            state.worktrees = pool.occupied(tasks);
        } else if let Some(shared) = folders.shared_state(base) {
            let misplaced =
                tasks.working_away_from(&shared, &tasks.released_tasks(&paused));
            state.on_other_branches =
                misplaced.iter().map(|task| task.id.clone()).collect();
            state.shared_folder = Some(shared);
        }
        Ok(RunningState { agents, calls, room, blockers, paused, ..state })
    }
}

fn without_branch(tasks: &Board) -> BTreeSet<TaskId> {
    let mut started = tasks.started();
    started.retain(|task| tasks.branch_of(task).is_none());
    started.into_iter().map(|task| task.id.clone()).collect()
}

/// Return the branches with accepted work that `base` does not have.
fn accepted_unmerged(
    tasks: &Board,
    project: &Checkout,
    base: &BranchName,
    errors: &mut Vec<Failure>,
) -> Vec<BranchName> {
    let accepted = tasks.accepted_branches();
    if accepted.is_empty() {
        return Vec::new();
    }
    let beyond = or_default(project.branches_beyond(base), errors);
    let unmerged =
        accepted.into_iter().filter(|branch| beyond.contains(&branch.to_string()));
    unmerged.cloned().collect()
}

/// Return the value, or an empty one, and keep the failure. The same one is kept once.
pub fn or_default<T: Default>(value: Result<T>, errors: &mut Vec<Failure>) -> T {
    value.unwrap_or_else(|failure| {
        if !errors.contains(&failure) {
            errors.push(failure);
        }
        T::default()
    })
}
