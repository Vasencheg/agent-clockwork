//! Calls: who has to act on what, so that the work goes on.
//!
//! They are computed from the board and the agents each time and are not saved. A call
//! goes to the nearest planner above the task, to the planner in the room, or to the
//! person when no planner can hear it.

use std::collections::BTreeMap;

use crate::agent_status::{AgentStatus, AgentStatuses};
use crate::board::Board;
use crate::branch_blocker::BranchBlocker;
use crate::failure::{Failure, Remedy};
use crate::names::{ProposalId, RoleName, TaskId};
use crate::proposal::{Proposal, ProposalMap, open_proposals};
use crate::question::{Audience, Question};
use crate::readiness::Readiness;
use crate::room::RoomStatus;
use crate::stage::Stage;
use crate::task::{Halt, Task};

/// Why a call is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallReason {
    Asked,
    Stopped,
    StartFailed,
    AgentUnreachable,
    AgentBlocked,
    AgentFaulted,
    AgentIdle,
    AgentNotBegun,
    CheckFailed,
    OutOfDate,
    MissingBranch,
    RenamedBranch,
    UnmergedBranch,
    Stranded,
    PartsFinished,
    ToAccept,
    ToPlan,
    Proposed,
}

impl CallReason {
    /// Return what is said about the task.
    pub fn as_text(self) -> &'static str {
        match self {
            CallReason::Asked => "asked a question",
            CallReason::Stopped => "is stopped",
            CallReason::StartFailed => "could not be started or told",
            CallReason::AgentUnreachable => "has an agent whose state cannot be read",
            CallReason::AgentBlocked => "has an agent waiting at a dialog",
            CallReason::AgentFaulted => "has an agent that failed",
            CallReason::AgentIdle => {
                "has an agent that ended its turn without handing over"
            }
            CallReason::AgentNotBegun => {
                "has an agent that waits and has not finished one turn"
            }
            CallReason::CheckFailed => "did not pass",
            CallReason::OutOfDate => "was built on something that has changed since",
            CallReason::MissingBranch => "has no branch to work on",
            CallReason::RenamedBranch => "has a branch with another name in git",
            CallReason::UnmergedBranch => "waits for a merge",
            CallReason::Stranded => "needs something no task will deliver now",
            CallReason::PartsFinished => "has all tasks beneath it finished",
            CallReason::ToAccept => "is finished and waits to be accepted",
            CallReason::ToPlan => "waits to be planned",
            CallReason::Proposed => "led to a proposal",
        }
    }

    /// Return the name under which a board records that a call was told.
    fn recorded_name(self) -> &'static str {
        match self {
            CallReason::Asked => "ASKED",
            CallReason::Stopped => "STOPPED",
            CallReason::StartFailed => "START_FAILED",
            CallReason::AgentUnreachable => "AGENT_UNREACHABLE",
            CallReason::AgentBlocked => "AGENT_BLOCKED",
            CallReason::AgentFaulted => "AGENT_FAULTED",
            CallReason::AgentIdle => "AGENT_IDLE",
            CallReason::AgentNotBegun => "AGENT_NOT_BEGUN",
            CallReason::CheckFailed => "CHECK_FAILED",
            CallReason::OutOfDate => "OUT_OF_DATE",
            CallReason::MissingBranch => "MISSING_BRANCH",
            CallReason::RenamedBranch => "RENAMED_BRANCH",
            CallReason::UnmergedBranch => "UNMERGED_BRANCH",
            CallReason::Stranded => "STRANDED",
            CallReason::PartsFinished => "PARTS_FINISHED",
            CallReason::ToAccept => "TO_ACCEPT",
            CallReason::ToPlan => "TO_PLAN",
            CallReason::Proposed => "PROPOSED",
        }
    }
}

/// Who has to act.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recipient {
    Person,
    /// The agent that plans, on the task it was given.
    Planner {
        task: TaskId,
        role: RoleName,
    },
    /// The agent in the planning room.
    Room {
        role: RoleName,
    },
}

/// One call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// `None` for a proposal that came from no task on this board.
    pub task: Option<TaskId>,
    pub recipient: Recipient,
    pub reason: CallReason,
    /// The question, or the reason of a stop.
    pub detail: String,
    /// How often the work was sent back, or the turn of the agent: it tells a call from
    /// an earlier one of the same kind.
    pub round: u64,
    /// Which proposal is to be decided.
    pub proposal: Option<ProposalId>,
    /// What to do about a start that failed, where that is known.
    pub remedy: Option<Remedy>,
}

impl Call {
    fn new(task: &Task, recipient: Recipient, reason: CallReason) -> Call {
        Call {
            task: Some(task.id.clone()),
            recipient,
            reason,
            detail: String::new(),
            round: 0,
            proposal: None,
            remedy: None,
        }
    }

    fn with_detail(self, detail: &str) -> Call {
        Call { detail: detail.to_string(), ..self }
    }

    fn with_round(self, round: u64) -> Call {
        Call { round, ..self }
    }

    /// Return the line that records that its recipient was told this.
    pub fn record(&self) -> String {
        match &self.recipient {
            Recipient::Person => self.record_for_person(),
            Recipient::Planner { task, .. } => self.record_for(&task.to_string()),
            Recipient::Room { .. } => self.record_for(ROOM),
        }
    }

    /// Return the line that records that the person was told this.
    pub fn record_for_person(&self) -> String {
        self.record_for("person")
    }

    /// Return the line that records that `recipient` was told this.
    fn record_for(&self, recipient: &str) -> String {
        let task = self.task.as_ref().map_or("None".to_string(), TaskId::to_string);
        // What a host says about its failure can differ each time.
        let detail = match (self.reason, &self.proposal) {
            (CallReason::AgentUnreachable | CallReason::StartFailed, _) => {
                String::new()
            }
            (_, Some(proposal)) => format!("{proposal} {}", self.detail),
            (_, None) => self.detail.clone(),
        };
        format!(
            "{recipient}|{task}|{}|{}|{detail}",
            self.reason.recorded_name(),
            self.round
        )
    }
}

/// How the agent in the room is called in a record.
const ROOM: &str = "room";

/// Return the line that records that the agent of a stopped task was asked to commit.
pub fn stop_record(task: &Task, halt: &Halt) -> String {
    let recipient =
        Recipient::Planner { task: task.id.clone(), role: task.role.clone() };
    let call = Call::new(task, recipient, CallReason::Stopped);
    call.with_detail(&halt.reason).record_for(&task.id.to_string())
}

/// Return the line that records that the room was told to plan the task.
pub fn plan_record(task: &Task, role: &RoleName) -> String {
    let recipient = Recipient::Room { role: role.clone() };
    Call::new(task, recipient, CallReason::ToPlan).record_for(ROOM)
}

/// Return whether a recorded call was about a question or a stop that `after` has no
/// more as it was `before`. If it comes again, it is told again.
pub fn is_record_ended(record: &str, before: &Task, after: &Task) -> bool {
    let mut parts = record.split('|').skip(1);
    let task = parts.next();
    let reason = parts.next();
    let is_about = |expected: CallReason| reason == Some(expected.recorded_name());
    let is_ended = (is_about(CallReason::Asked) && after.question != before.question)
        || (is_about(CallReason::Stopped) && after.stopped_by != before.stopped_by);
    is_ended && task == Some(after.id.to_string().as_str())
}

/// Return the calls that the planner of a goal would get if it were there.
pub fn calls_for_planner(
    goal: &TaskId,
    board: &Board,
    agents: &AgentStatuses,
) -> Vec<Call> {
    let mut agents = agents.clone();
    agents.insert(goal.clone(), AgentStatus::Idle { turn: 0 });
    let mut calls = CallSources {
        board,
        agents: &agents,
        room: None,
        proposals: &ProposalMap::new(),
        blockers: &BTreeMap::new(),
        failed_starts: &BTreeMap::new(),
    }
    .pending();
    calls.retain(
        |call| matches!(&call.recipient, Recipient::Planner { task, .. } if task == goal),
    );
    calls
}

/// What calls are made of.
pub struct CallSources<'a> {
    pub board: &'a Board,
    pub agents: &'a AgentStatuses,
    pub room: Option<&'a RoomStatus>,
    pub proposals: &'a ProposalMap,
    pub blockers: &'a BTreeMap<TaskId, BranchBlocker>,
    /// Why tasks could not be started, or their agents not told, in the last round.
    pub failed_starts: &'a BTreeMap<TaskId, Failure>,
}

impl CallSources<'_> {
    /// Return all calls. A task that is stopped and has a question makes two: different
    /// people may settle them.
    pub fn pending(&self) -> Vec<Call> {
        let mut calls = Vec::new();
        for task in self.board.tasks() {
            calls.extend(self.call_for(task));
            if task.stopped_by.is_some()
                && let Some(question) = task.pending_question()
            {
                calls.push(self.about_question(task, question));
            }
        }
        for (id, blocker) in self.blockers {
            if blocker.needs_decision() {
                let call = self.about_branch(id, blocker);
                // Many tasks can wait for the name of one branch.
                if call.as_ref().is_some_and(|call| !calls.contains(call)) {
                    calls.extend(call);
                }
            }
        }
        for proposal in open_proposals(self.proposals) {
            if self.board.is_decided_with_goal(&proposal) {
                continue;
            }
            calls.push(Call {
                task: proposal.task.filter(|id| self.board.get(id).is_some()),
                recipient: self.in_room(),
                reason: CallReason::Proposed,
                detail: proposal.title,
                round: 0,
                proposal: Some(proposal.id),
                remedy: None,
            });
        }
        calls
    }

    /// Return the most pressing call about the task.
    fn call_for(&self, task: &Task) -> Option<Call> {
        let planner = self.planner_above(task, None);
        if task.stage.is_terminal() {
            return self.about_finished(task, planner);
        }
        if let Some(halt) = &task.stopped_by {
            let call = Call::new(task, planner, CallReason::Stopped);
            return Some(call.with_detail(&halt.reason));
        }
        if let Some(question) = task.pending_question() {
            return Some(self.about_question(task, question));
        }
        let about_agent = self.about_agent(task);
        if about_agent.is_some() {
            return about_agent;
        }
        // A new task was not started, and the planner of a goal in progress not brought
        // back.
        let is_leaf = self.board.is_leaf(&task.id);
        let expected = if is_leaf { Stage::New } else { Stage::InProgress };
        if let Some(failure) = self.failed_starts.get(&task.id)
            && task.stage == expected
        {
            let call = Call::new(task, Recipient::Person, CallReason::StartFailed);
            let remedy = failure.remedy.clone();
            return Some(Call { remedy, ..call.with_detail(&failure.because) });
        }
        let readiness = self.board.readiness(task);
        if matches!(readiness, Readiness::Stranded(_)) {
            return Some(Call::new(task, planner, CallReason::Stranded));
        }
        if let Some(room) = self.room
            && readiness == Readiness::Ready
            && self.board.is_planned_in_room(task, &room.role)
        {
            return Some(Call::new(task, self.in_room(), CallReason::ToPlan));
        }
        let beneath = self.board.children(&task.id);
        let is_settled = |child: &&Task| {
            child.stage.is_terminal()
                && !child.has_open_failure()
                && !(child.stage == Stage::Fixed && self.board.is_out_of_date(child))
        };
        if beneath.is_empty()
            || !beneath.iter().all(is_settled)
            || self.board.has_unfinished_beneath(&task.id)
        {
            return None;
        }
        let recipient = self.planner_from(Some(task), None);
        let call = Call::new(task, recipient, CallReason::PartsFinished);
        let call = call.with_round(task.sent_back);
        // More work may be planned that is not on the board yet.
        Some(match self.board.unproduced_contracts(&task.id) {
            Some(missing) => {
                let names: Vec<_> =
                    missing.names.iter().map(ToString::to_string).collect();
                let names = names.join(", ");
                call.with_detail(&format!("no task there promises {names}"))
            }
            None => call,
        })
    }

    /// Return the open proposals that no planner with a task decides: they are for the
    /// room.
    pub fn proposals_for_room(&self) -> Vec<Proposal> {
        let mut proposals = open_proposals(self.proposals);
        proposals.retain(|proposal| {
            let task = proposal.task.as_ref().and_then(|id| self.board.get(id));
            let planner = self.planner_from(task, None);
            !self.board.is_decided_with_goal(proposal)
                || !matches!(planner, Recipient::Planner { .. })
        });
        proposals
    }

    /// Return the call about an agent that only the person can help.
    fn about_agent(&self, task: &Task) -> Option<Call> {
        let to_person = |reason| Call::new(task, Recipient::Person, reason);
        match self.agents.get(&task.id)? {
            AgentStatus::Blocked { turn, .. } => {
                Some(to_person(CallReason::AgentBlocked).with_round(*turn))
            }
            AgentStatus::Faulted { turn } => {
                Some(to_person(CallReason::AgentFaulted).with_round(*turn))
            }
            AgentStatus::Unreachable { because } => {
                Some(to_person(CallReason::AgentUnreachable).with_detail(because))
            }
            AgentStatus::Idle { turn }
                if task.stage == Stage::InProgress && self.board.is_leaf(&task.id) =>
            {
                let has_begun = *turn > 0;
                let reason = if has_begun {
                    CallReason::AgentIdle
                } else {
                    CallReason::AgentNotBegun
                };
                Some(to_person(reason).with_round(*turn))
            }
            // Its agent rests rightly, or works, or the motor deals with it.
            AgentStatus::Idle { .. }
            | AgentStatus::Starting
            | AgentStatus::Working { .. }
            | AgentStatus::Exited { .. }
            | AgentStatus::NotStarted
            | AgentStatus::Unreported { .. }
            | AgentStatus::Untracked { .. } => None,
        }
    }

    /// Return the call about finished work that is not accepted yet.
    fn about_finished(&self, task: &Task, planner: Recipient) -> Option<Call> {
        let parent = self.board.parent_of(task);
        // What a finished goal has beneath it is settled with the goal, unless other
        // work waits for a check there that failed. No act is left beneath an abandoned one.
        let is_settled = parent.is_some_and(|goal| goal.stage.is_terminal())
            && (self.board.is_under_abandoned(&task.id)
                || !self.board.is_failure_awaited(task));
        if task.stage != Stage::Fixed || is_settled {
            return None;
        }
        let call = |recipient, reason| {
            Some(Call::new(task, recipient, reason).with_round(task.sent_back))
        };
        if self.board.is_out_of_date(task) {
            // Its goal is called when all beneath it is finished.
            if parent.is_some_and(|goal| self.board.has_unfinished_beneath(&goal.id)) {
                return None;
            }
            return call(planner, CallReason::OutOfDate);
        }
        if task.has_failed_check() {
            if self.board.is_being_redone(task) {
                return None;
            }
            return call(planner, CallReason::CheckFailed);
        }
        if parent.is_none() && self.board.acceptance_blocker(task).is_none() {
            return call(Recipient::Person, CallReason::ToAccept);
        }
        None
    }

    /// Return the call about a question. It goes to the person where no planner above
    /// has the role that was asked.
    fn about_question(&self, task: &Task, question: &Question) -> Call {
        let recipient = match &question.audience {
            Audience::Person => Recipient::Person,
            Audience::Role(role) => self.planner_above(task, Some(role)),
        };
        Call::new(task, recipient, CallReason::Asked).with_detail(&question.text)
    }

    /// Return the call about a task that its branch holds up.
    fn about_branch(&self, id: &TaskId, blocker: &BranchBlocker) -> Option<Call> {
        match blocker {
            BranchBlocker::Missing { goal } => {
                let goal = self.board.get(goal)?;
                let planner = self.planner_above(goal, None);
                Some(Call::new(goal, planner, CallReason::MissingBranch))
            }
            BranchBlocker::Unmerged { .. } => {
                let task = self.board.get(id)?;
                let planner = self.planner_above(task, None);
                let call = Call::new(task, planner, CallReason::UnmergedBranch);
                Some(call.with_detail(&blocker.as_failure().because))
            }
            BranchBlocker::Unknown { because } => {
                let task = self.board.get(id)?;
                let call = Call::new(task, Recipient::Person, CallReason::StartFailed);
                Some(call.with_detail(because))
            }
            BranchBlocker::Renamed { goal, .. } => {
                let goal = self.board.get(goal)?;
                let planner = self.planner_above(goal, None);
                let call = Call::new(goal, planner, CallReason::RenamedBranch);
                Some(call.with_detail(&blocker.as_failure().because))
            }
        }
    }

    fn planner_above(&self, task: &Task, role: Option<&RoleName>) -> Recipient {
        self.planner_from(self.board.parent_of(task), role)
    }

    /// Return the nearest planner from `start` upwards that has an agent, else the one
    /// in the room, else the person. With `role`, only a planner of that role counts.
    fn planner_from(&self, start: Option<&Task>, role: Option<&RoleName>) -> Recipient {
        let is_wanted = |asking: &RoleName| role.is_none_or(|role| role == asking);
        let has_agent = |goal: &&Task| {
            matches!(
                self.agents.get(&goal.id),
                Some(
                    AgentStatus::Starting
                        | AgentStatus::Working { .. }
                        | AgentStatus::Idle { .. }
                        | AgentStatus::Blocked { .. }
                        | AgentStatus::Faulted { .. }
                )
            )
        };
        if let Some(start) = start {
            let above = self.board.ancestors(&start.id);
            for goal in [start].into_iter().chain(above) {
                if !self.board.is_leaf(&goal.id)
                    && has_agent(&goal)
                    && is_wanted(&goal.role)
                {
                    return Recipient::Planner {
                        task: goal.id.clone(),
                        role: goal.role.clone(),
                    };
                }
            }
        }
        match self.room {
            Some(room) if is_wanted(&room.role) => self.in_room(),
            _ => Recipient::Person,
        }
    }

    /// Return the agent in the room, or the person when it cannot be told anything.
    fn in_room(&self) -> Recipient {
        match self.room {
            Some(room) if room.can_be_told() => {
                Recipient::Room { role: room.role.clone() }
            }
            _ => Recipient::Person,
        }
    }
}
