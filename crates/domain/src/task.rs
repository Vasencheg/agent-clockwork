//! One task: what is to be done, by which role, and how far it is. Its stage and its
//! contracts change together, in `task_change.rs`.

use crate::actor::Actor;
use crate::contract::{BuiltOn, Contract, ContractRef};
use crate::conversation::Conversation;
use crate::failure::{Failure, Remedy, Result, fail};
use crate::names::{BranchName, ContractName, ResourceId, RoleName, TaskId};
use crate::question::Question;
use crate::stage::{Priority, Stage, TaskKind};

/// How often work is sent back before the engine stops it.
pub const MAX_RETURNS: u64 = 3;

/// How many agents a task may lose before it is stopped.
pub const MAX_AGENT_LOSSES: u64 = 3;

/// What stands in the brief before the reason why the task was abandoned.
const ABANDONED_MARK: &str = "\u{2014} given up: ";

/// The same before the reason why the work was sent back.
const RETURNED_MARK: &str = "\u{2014} returned: ";

/// What stopped the work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HaltKind {
    Environment,
    Escalation,
}

impl HaltKind {
    pub const ALL: [HaltKind; 2] = [HaltKind::Environment, HaltKind::Escalation];

    /// Return the kind of that name, or `None`.
    pub fn from_text(word: &str) -> Option<HaltKind> {
        HaltKind::ALL.into_iter().find(|kind| kind.as_text() == word)
    }

    /// Return the word that names it.
    pub fn as_text(self) -> &'static str {
        match self {
            HaltKind::Environment => "environment",
            HaltKind::Escalation => "escalation",
        }
    }
}

/// Why the work is stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Halt {
    pub kind: HaltKind,
    pub reason: String,
}

impl Halt {
    /// Return the halt, or refuse one without a reason.
    pub fn checked(self) -> Result<Halt> {
        if self.reason.trim().is_empty() {
            return fail(
                "a halt needs a reason: the one who lifts it may not know what happened",
            );
        }
        Ok(self)
    }
}

/// One checkpoint: what was done, and the commit that holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub message: String,
    pub commit: String,
}

impl Step {
    /// Return the step, or refuse one that does not say what was done or where it is.
    pub fn checked(self) -> Result<Step> {
        if self.message.trim().is_empty() {
            return fail("a step needs a message saying what was done");
        }
        if self.commit.trim().is_empty() {
            return fail("a step needs the commit that holds it");
        }
        Ok(self)
    }
}

/// One unit of work. It names its parent, and nothing names its children: they are
/// found on the board, so the two can never disagree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: TaskId,
    pub role: RoleName,
    pub kind: TaskKind,
    pub title: String,
    pub brief: String,
    pub stage: Stage,
    pub parent: Option<TaskId>,
    pub stopped_by: Option<Halt>,
    pub provides: Vec<Contract>,
    pub requires: Vec<ContractRef>,
    pub resources: Vec<ResourceId>,
    pub priority: Priority,
    /// When it was put on the board, in milliseconds since 1970, UTC. `None` if not
    /// recorded, as with the author.
    pub added: Option<i64>,
    pub created_by: Option<Actor>,
    pub branch: Option<BranchName>,
    pub question: Option<Question>,
    /// The checkpoints, the oldest first.
    pub steps: Vec<Step>,
    /// How often its agent was lost.
    pub agents_lost: u64,
    /// How often the work was sent back.
    pub sent_back: u64,
    /// How many questions the person got from it since it was last taken up.
    pub questions_to_person: u64,
    /// What it was given when it was worked on.
    pub built_on: Vec<BuiltOn>,
    pub conversation: Option<Conversation>,
    /// Whether an agent was started on it. Not each of them names its conversation.
    pub agent_started: bool,
}

impl Task {
    /// Return a new task: nothing is promised, needed or done.
    pub fn new(id: TaskId, role: RoleName, title: &str) -> Task {
        Task {
            id,
            role,
            kind: TaskKind::Task,
            title: title.to_string(),
            brief: String::new(),
            stage: Stage::New,
            parent: None,
            stopped_by: None,
            provides: Vec::new(),
            requires: Vec::new(),
            resources: Vec::new(),
            priority: Priority::Normal,
            added: None,
            created_by: None,
            branch: None,
            question: None,
            steps: Vec::new(),
            agents_lost: 0,
            sent_back: 0,
            questions_to_person: 0,
            built_on: Vec::new(),
            conversation: None,
            agent_started: false,
        }
    }

    /// Return the task, or why there can be none like it.
    pub fn checked(self) -> Result<Task> {
        let id = &self.id;
        if self.title.trim().is_empty() {
            return fail(format!(
                "{id} has no title. An ID is not enough to know what the task is."
            ));
        }
        for (index, contract) in self.provides.iter().enumerate() {
            if self.provides[..index].iter().any(|other| other.name == contract.name) {
                return fail(format!(
                    "{id} promises the same name twice: {}",
                    contract.name
                ));
            }
        }
        if self.parent.as_ref() == Some(id) {
            return fail(format!("{id} cannot contain itself"));
        }
        if self.stopped_by.is_some() && self.stage.is_terminal() {
            return fail(format!(
                "{id} is {}, and finished work cannot be stopped",
                self.stage.as_text()
            ));
        }
        Ok(self)
    }

    /// Return whether an agent of its own was ever started on it.
    pub fn has_had_agent(&self) -> bool {
        self.agent_started || self.conversation.is_some()
    }

    /// Return the contract promised under that name.
    pub fn promise(&self, name: &ContractName) -> Option<&Contract> {
        self.provides.iter().find(|contract| contract.name == *name)
    }

    /// Return whether a verdict that this task delivers is `fail`.
    pub fn has_failed_check(&self) -> bool {
        self.provides.iter().any(Contract::failed)
    }

    /// Return whether it was handed over with a failed check that no one has accepted.
    pub fn has_open_failure(&self) -> bool {
        self.stage == Stage::Fixed && self.has_failed_check()
    }

    /// Return whether other tasks can build on what was delivered for this promise. A
    /// check that failed stops them until a planner accepts it all the same. Work that
    /// was given up delivers nothing, whatever it had delivered before.
    pub fn is_usable(&self, promise: &Contract) -> bool {
        self.stage.publishes()
            && promise.is_met()
            && (!promise.failed() || self.stage == Stage::Closed)
    }

    /// Return whether an agent has worked on it: one of its own, or that in the room.
    pub fn was_begun(&self) -> bool {
        self.stage != Stage::New
            || self.has_had_agent()
            || self.sent_back > 0
            || !self.steps.is_empty()
    }

    /// Return the question that has no answer yet.
    pub fn pending_question(&self) -> Option<&Question> {
        self.question.as_ref().filter(|question| question.answer.is_none())
    }

    /// Return whether the task is neither stopped nor waiting for an answer.
    pub fn can_continue(&self) -> bool {
        self.stopped_by.is_none() && self.pending_question().is_none()
    }

    /// Return why the task was abandoned, or an empty text.
    pub fn reason_abandoned(&self) -> &str {
        if self.stage != Stage::Abandoned {
            return "";
        }
        self.latest_note(ABANDONED_MARK)
    }

    /// Return why the work was sent back the last time, or an empty text.
    pub fn why_returned(&self) -> &str {
        self.latest_note(RETURNED_MARK)
    }

    fn latest_note(&self, mark: &str) -> &str {
        self.brief.rsplit_once(mark).map_or("", |(_, note)| note.trim())
    }

    /// Return whether `actor` may do the work: an agent of its role, or a person.
    pub fn is_done_by(&self, actor: &Actor) -> bool {
        match actor {
            Actor::Person(_) => true,
            Actor::Agent(role) => *role == self.role,
        }
    }

    /// Refuse if the task is stopped.
    pub fn check_may_run_commands(&self) -> Result<()> {
        match &self.stopped_by {
            None => Ok(()),
            Some(halt) => {
                let reason = halt.reason.trim_end_matches('.');
                let because = format!("{} is stopped: {reason}.", self.id);
                let remedy = Remedy::WaitForLift(self.id.clone());
                Err(Failure::new(because).with(remedy))
            }
        }
    }

    /// Return whether its question is whether to merge, answered or not.
    pub fn asks_to_merge(&self) -> bool {
        self.question.as_ref().is_some_and(|question| question.merge.is_some())
    }
}
