//! What happened on a board. Events are written down after a change was saved: the
//! board itself never depends on them.

use crate::actor::Actor;
use crate::call::CallReason;
use crate::contract::ContractRef;
use crate::failure::Remedy;
use crate::names::{BranchName, ProposalId, ResourceId, RoleName, TaskId, TopicName};
use crate::question::Audience;
use crate::stage::{Priority, Stage};
use crate::task::{Halt, Step};

/// One thing that happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A promise was kept.
    ContractDelivered {
        contract: ContractRef,
    },
    /// What was delivered counts no more, for the reason that is given.
    ContractWithdrawn {
        contract: ContractRef,
        reason: String,
    },
    TaskMoved {
        task: TaskId,
        before: Stage,
        after: Stage,
        /// What was done, or why it was accepted. Empty for other moves.
        report: String,
    },
    TaskHalted {
        task: TaskId,
        halt: Halt,
    },
    TaskLifted {
        task: TaskId,
    },
    QuestionAsked {
        task: TaskId,
        audience: Audience,
    },
    QuestionAnswered {
        task: TaskId,
        author: Actor,
    },
    /// New files that git does not track came along to the branch of a started task.
    NewFilesTaken {
        task: TaskId,
        files: Vec<String>,
    },
    /// An agent was started on a task.
    AgentStarted {
        task: TaskId,
        role: RoleName,
        /// Its program, and the model and effort that the settings ask for.
        agent: String,
        host: String,
        /// Which version of the engine and of each skill it was started with.
        versions: Vec<(String, String)>,
    },
    /// An agent went on after its terminal had closed, and was ended.
    AgentLeftRunning {
        /// The ID of its task or of the room.
        agent: String,
    },
    /// An agent was started in the room.
    RoomEntered {
        role: RoleName,
        /// Whether it went on in its last conversation.
        is_resumed: bool,
        /// Who or what needed it.
        because: String,
    },
    /// An agent that waited was told what is new.
    AgentCarriedOn {
        task: TaskId,
        role: RoleName,
    },
    /// The person or a planner was told to act.
    CallTold {
        task: Option<TaskId>,
        /// The role of the agent, or the person.
        recipient: String,
        reason: CallReason,
        proposal: Option<ProposalId>,
    },
    MotorStarted {
        slots: u64,
        /// The seconds between two rounds.
        interval: u64,
    },
    MotorStopped {
        because: String,
    },
    /// An agent could not be told now.
    AgentNotTold {
        task: TaskId,
        because: String,
        remedy: Option<Remedy>,
    },
    /// A change was saved, but something that follows from it was not done.
    FollowUpFailed {
        because: String,
        remedy: Option<Remedy>,
    },
    /// The folder of a branch went, because all work there is accepted.
    FolderRemoved {
        folder: String,
    },
    FolderNotRemoved {
        folder: String,
        because: String,
    },
    /// The work on a branch is over, and it had no commits of its own.
    BranchDeleted {
        branch: BranchName,
    },
    /// A task got a branch, or another name for the one it had.
    BranchNamed {
        task: TaskId,
        before: Option<BranchName>,
        after: BranchName,
    },
    /// Work was committed, and the commit was recorded on its task.
    StepTaken {
        task: TaskId,
        role: RoleName,
        step: Step,
    },
    /// What a task asks for was changed before an agent began it.
    TaskEdited {
        task: TaskId,
        /// The brief as it was, if there is another one now.
        old_brief: Option<String>,
        added_needs: Vec<ContractRef>,
        removed_needs: Vec<ContractRef>,
    },
    PriorityChanged {
        task: TaskId,
        before: Priority,
        after: Priority,
    },
    ProposalFiled {
        proposal: ProposalId,
        author: RoleName,
    },
    /// It became a task, or was turned down where none is named.
    ProposalResolved {
        proposal: ProposalId,
        became: Option<TaskId>,
    },
    /// A file was kept with a task, under that name.
    EvidenceKept {
        task: TaskId,
        role: RoleName,
        name: String,
    },
    NoteWritten {
        role: RoleName,
        topic: TopicName,
        /// A planner and the person write notes for other roles too.
        author: Actor,
        /// Whether there was a note about the topic before. It is written to the journal
        /// and nothing reads it back yet. Before a reader uses it, check whether it needs
        /// the text of the note instead of this answer.
        is_corrected: bool,
    },
    /// The person took a role from outside onto the board.
    RoleInstalled {
        role: RoleName,
    },
    ResourceDeclared {
        resource: ResourceId,
        capacity: u64,
    },
    ResourceUndeclared {
        resource: ResourceId,
    },
}
