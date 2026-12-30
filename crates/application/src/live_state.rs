//! What a board shows only together with its agents and git: who is at work, what holds
//! tasks up, and who has to act. The board, the motor and the notices read it here, so
//! they agree.

use std::collections::BTreeMap;
use std::path::Path;

use cwk_adapters::settings::Settings;
use cwk_adapters::{delivery_log, room_file, worktrees};
use cwk_domain::agent_status::AgentStatuses;
use cwk_domain::board::Board;
use cwk_domain::branch_blocker::BranchBlocker;
use cwk_domain::call::{Call, CallSources};
use cwk_domain::failure::Result;
use cwk_domain::names::TaskId;
use cwk_domain::proposal::{Proposal, ProposalMap};
use cwk_domain::room::RoomStatus;

use crate::agent_monitor::live_agents;
use crate::branch_checker::BranchChecker;
use crate::folders::Folders;

/// How the agents do, and the calls that follow from it.
pub struct LiveState {
    pub agents: AgentStatuses,
    pub room: Option<RoomStatus>,
    pub folders: Folders,
    pub blockers: BTreeMap<TaskId, BranchBlocker>,
    pub calls: Vec<Call>,
    /// The open proposals that only the room or the person decides.
    pub proposals_for_room: Vec<Proposal>,
}

impl LiveState {
    /// Ask the host about the agents, and git about the branches.
    pub fn read(
        root: &Path,
        board: &Board,
        settings: &Settings,
        proposals: &ProposalMap,
    ) -> Result<LiveState> {
        let base = settings.base()?;
        let status_of = |name: &str| settings.host.status_of(name, root);
        let agents = live_agents(board, &status_of);
        let room = room_file::read(root)?.map(|room| RoomStatus {
            agent: status_of(&room.id.to_string()),
            role: room.role,
        });
        let folders = Folders::find(worktrees::project_of(root)?)?;
        let blockers =
            BranchChecker { project: &folders.project, base }.blockers(board)?;
        let sources = CallSources {
            board,
            agents: &agents,
            room: room.as_ref(),
            proposals,
            blockers: &blockers,
            failed_starts: &delivery_log::failed_starts(root),
        };
        let records = delivery_log::told_calls(root);
        let calls = records.with_escalations(sources.pending());
        let proposals_for_room = sources.proposals_for_room();
        Ok(LiveState { agents, room, folders, blockers, calls, proposals_for_room })
    }
}
