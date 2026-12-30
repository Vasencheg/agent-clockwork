//! Decide whether a task may start now, and take its place on the machine.
//!
//! What stands in the way is asked here: the folder, the branch, the resources, and
//! what other projects hold. All of it happens while the project folder is locked,
//! because only one task at a time may have it.

use std::path::Path;

use cwk_adapters::role_setups::RoleSetups;
use cwk_adapters::settings::Settings;
use cwk_adapters::store::Store;
use cwk_adapters::{roles, room_file, worktrees};
use cwk_domain::actor::Actor;
use cwk_domain::agent_status::AgentStatuses;
use cwk_domain::board::Board;
use cwk_domain::change::Change;
use cwk_domain::failure::{Failure, Result};
use cwk_domain::names::TaskId;
use cwk_domain::task::Task;
use cwk_operations::Situation;
use cwk_operations::running::{self, Surroundings};

use crate::agent_launcher::{AgentLauncher, FailedLaunch};
use crate::agent_monitor::live_agents;
use crate::branch_checker::BranchChecker;
use crate::folder_allocator::FolderAllocator;
use crate::folders::Folders;
use crate::machine::Machine;
use crate::resources::with_shared;
use crate::session_hook::InstructionWriter;
use crate::start_queue::tasks_keeping_slots;

/// Starts tasks of one board for the person, an agent or the motor.
pub struct TaskStarter<'a> {
    pub root: &'a Path,
    pub actor: &'a Actor,
}

impl TaskStarter<'_> {
    /// Start an agent on a task, and mark the task as in progress.
    pub fn start(&self, id: &TaskId, writer: &dyn InstructionWriter) -> Result<Change> {
        let _machine_lock = Machine { root: self.root }.lock()?;
        self.start_on_locked_machine(id, writer)
    }

    /// Do the same for a caller that has the lock of the machine.
    pub fn start_on_locked_machine(
        &self,
        id: &TaskId,
        writer: &dyn InstructionWriter,
    ) -> Result<Change> {
        let machine = Machine { root: self.root };
        let project = worktrees::project_of(self.root)?;
        let _project_lock = project.lock()?;
        let settings = Settings::read(self.root)?;
        let folders = Folders::find(project)?;
        let decide = || self.decide(id, &settings, &folders);
        let (store, change) = decide()?;
        let board = store.board.clone();
        let task = board.find(id)?;
        // Written while the project is locked: until then the task can be edited.
        let instructions = writer.for_task(id)?;
        let (setups, roles) = (RoleSetups::read(self.root)?, roles::read(self.root)?);
        // Before the start, and after all that can fail without an agent: no agent may
        // work where the other projects do not know of it.
        let before = machine.add_claim(task)?;
        let launcher = AgentLauncher {
            root: self.root,
            settings: &settings,
            setups: &setups,
            roles: &roles,
        };
        let allocator = FolderAllocator {
            root: self.root,
            settings: &settings,
            board: &board,
            folders: &folders,
        };
        let started = launcher.launch(
            task,
            (store, change),
            &allocator,
            &instructions,
            None,
            decide,
        );
        started.map_err(|FailedLaunch { failure, is_agent_at_work }| {
            if is_agent_at_work {
                return failure;
            }
            match machine.replace_claims(before) {
                Ok(_) => failure,
                Err(fault) => {
                    let because = failure.because;
                    let because = format!(
                        "{because} Its place on the machine stays taken: {fault}"
                    );
                    Failure { because, ..failure }
                }
            }
        })
    }

    /// Read the board, and decide whether the task may start. Nothing is saved.
    fn decide(
        &self,
        id: &TaskId,
        settings: &Settings,
        folders: &Folders,
    ) -> Result<(Store, Change)> {
        let store = Store::read(self.root)?;
        let (board, base) = (&store.board, settings.base()?);
        let status_of = |name: &str| settings.host.status_of(name, self.root);
        let agents = live_agents(board, &status_of);
        let keeping = tasks_keeping_slots(board, &agents, folders, settings)?;
        let pool = if settings.has_folder_for_each_branch {
            let status_of = |task: &Task| status_of(&task.id.to_string());
            Some(folders.pool(board, base, settings.max_folders()?, status_of))
        } else {
            None
        };
        let checker = BranchChecker { project: &folders.project, base };
        let blocker = match board.get(id) {
            Some(task) => checker.blocker_of(task, board)?,
            None => None,
        };
        let room = room_file::read(self.root)?;
        let change = running::start(
            id,
            &Surroundings {
                room: room.as_ref().map(|room| &room.role),
                released: &board.released_tasks(&keeping),
                external_usage: &Machine { root: self.root }.external_usage()?,
                worktree_pool: pool.as_ref(),
                blocker: blocker.as_ref(),
            },
            &Situation {
                actor: self.actor,
                board: &self.with_agents_at_work(id, board, agents),
                roles: &roles::read(self.root)?,
                proposals: &store.proposals,
                resources: &with_shared(store.resources.clone())?,
            },
        )?;
        Ok((store, change))
    }

    /// Return the board with the other tasks in progress whose agent is still at work:
    /// one that was answered in the middle of a turn holds what it takes.
    fn with_agents_at_work(
        &self,
        id: &TaskId,
        board: &Board,
        mut agents: AgentStatuses,
    ) -> Board {
        agents.remove(id);
        board.with_live_tasks(&agents)
    }
}
