//! The error of the whole engine: what is wrong, and what the reader can do about it.
//! What the reader can do is a value here, and `presenters/src/refusal.rs` words it.

use std::fmt;

use crate::names::{ResourceId, TaskId};

/// An act that leads out of a failure. A person is given the command for it, an agent
/// the skill: the words for both stand in the `presenters` crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Remedy {
    ListTasks,
    /// See what a task waits for.
    ShowTask(TaskId),
    LiftTask(TaskId),
    /// Open the terminal of the agent on a task, to tell it something.
    TellAgent(TaskId),
    OpenRoom,
    /// Give the room to another role.
    ChooseRoomRole,
    /// Look again at what the person decides on.
    ReadAgain(TaskId),
    NameBranch(TaskId),
    /// Name the branch of a task that is being made.
    NameNewBranch,
    /// Say which role acts.
    NameRole,
    /// Say how the delivered values were made, and where they came from.
    NameProvenance,
    /// Go on although a check failed, and say why that is right.
    GiveReason,
    /// Commit what a stopped task has, and wait until it is lifted.
    WaitForLift(TaskId),
    ListProposals,
    DecideProposals,
    DeclareResource(ResourceId),
    ListResources,
    ReleaseResource(ResourceId),
    ListNotes,
    /// Ask the person whether the branch of a task may be merged.
    AskToMerge(TaskId),
    ShowMotor,
    /// Say on the branch that work starts from that it is the one.
    RecordBaseBranch,
    /// Set the board up again, which adds what is missing.
    SetUpBoard,
    /// Say which of the offered roles are wanted.
    ChooseRoles,
    /// Let the new roles take the place of those that are there.
    ReplaceRoles,
    /// Type the same again: the board was changed meanwhile.
    RunAgain,
}

/// Something could not be read or was refused, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// The fact, as a sentence. No command is named in it.
    pub because: String,
    /// What can be done about it, if there is one thing to do.
    pub remedy: Option<Remedy>,
}

impl Failure {
    /// Return a failure that says only what is wrong.
    pub fn new(because: impl Into<String>) -> Failure {
        Failure { because: because.into(), remedy: None }
    }

    /// Return this failure with words before it that say what it is about.
    pub fn after(self, start: &str) -> Failure {
        Failure { because: format!("{start}: {}", self.because), ..self }
    }

    /// Return whether nothing was wrong but that the board was changed meanwhile, so
    /// the same can be tried again.
    pub fn is_from_changed_board(&self) -> bool {
        self.remedy == Some(Remedy::RunAgain)
    }

    /// Return this failure with what the reader can do about it.
    pub fn with(self, remedy: Remedy) -> Failure {
        Failure { remedy: Some(remedy), ..self }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.because)
    }
}

/// What a function returns that can fail: a value or a `Failure`.
pub type Result<T> = std::result::Result<T, Failure>;

/// Return a failure with this sentence.
pub fn fail<T>(because: impl Into<String>) -> Result<T> {
    Err(Failure::new(because))
}
