//! What waits for the person to decide, and their decisions on it.
//!
//! The person reads a while before they decide, and the board can change meanwhile. So
//! a decision counts only if the task is still as it was shown.

use std::path::Path;

use cwk_adapters::journal::Journal;
use cwk_adapters::settings::Settings;
use cwk_adapters::store::Store;
use cwk_adapters::{roles, store};
use cwk_domain::board::Board;
use cwk_domain::call::{CallReason, Recipient};
use cwk_domain::change::Change;
use cwk_domain::failure::Result;
use cwk_domain::handoff::{Acceptance, UnacceptedProducers};
use cwk_domain::names::TaskId;
use cwk_domain::stage::Stage;
use cwk_domain::task::Task;
use cwk_operations::{Situation, check_unchanged, question, review};

use crate::actions::Actions;
use crate::live_state::LiveState;

/// What the person decides on one task.
pub enum Decision {
    /// It has a question.
    Answer(Task),
    /// It is finished, and is accepted or sent back.
    Review { task: Task, report: String, acceptance: Acceptance },
    /// It is finished, and other work is accepted before it.
    AcceptOtherFirst { unaccepted: UnacceptedProducers, board: Board },
}

/// The tasks that wait for the person.
struct Waiting {
    board: Board,
    questions: Vec<TaskId>,
    finished: Vec<TaskId>,
}

impl Waiting {
    fn read(root: &Path) -> Result<Waiting> {
        let board = store::board(root)?;
        let settings = Settings::read(root)?;
        let proposals = store::proposals(root)?;
        let calls = LiveState::read(root, &board, &settings, &proposals)?.calls;
        let of_person = calls.iter().filter(|call| call.recipient == Recipient::Person);
        let called_for = |reason: CallReason| -> Vec<TaskId> {
            let calls = of_person.clone().filter(|call| call.reason == reason);
            calls.filter_map(|call| call.task.clone()).collect()
        };
        let mut finished = called_for(CallReason::ToAccept);
        finished.extend(board.accepted_later().into_iter().map(|later| later.task));
        let questions = called_for(CallReason::Asked);
        Ok(Waiting { finished: board.producers_first(finished), questions, board })
    }
}

impl Actions {
    /// Return the tasks that wait for the person: questions first, then finished work
    /// in the order in which it can be accepted.
    pub fn tasks_to_decide(&self) -> Result<Vec<TaskId>> {
        let Waiting { questions, finished, .. } = Waiting::read(&self.root)?;
        Ok([questions, finished].concat())
    }

    /// Return what is to be decided on a task that the person named: the question,
    /// answered or not, or the finished work. `None` if there is neither.
    pub fn decision_on(&self, id: &TaskId) -> Result<Option<Decision>> {
        let board = store::board(&self.root)?;
        let Some(task) = board.get(id) else {
            return Ok(None);
        };
        if task.stage == Stage::Fixed {
            return self.review_of(task).map(Some);
        }
        let has_question = task.question.is_some() && !task.stage.is_terminal();
        Ok(has_question.then(|| Decision::Answer(task.clone())))
    }

    /// Return what waits for the person on a task now, or `None` if nothing does any
    /// more.
    pub fn waiting_decision_on(&self, id: &TaskId) -> Result<Option<Decision>> {
        let Waiting { board, questions, finished } = Waiting::read(&self.root)?;
        let task = board.find(id)?;
        if questions.contains(id) {
            return Ok(Some(Decision::Answer(task.clone())));
        }
        if !finished.contains(id) {
            return Ok(None);
        }
        match board.acceptance_blocker(task) {
            Some(unaccepted) => {
                Ok(Some(Decision::AcceptOtherFirst { unaccepted, board }))
            }
            None => self.review_of(task).map(Some),
        }
    }

    fn review_of(&self, task: &Task) -> Result<Decision> {
        let report = Journal::read(&self.root)?.last_report(&task.id);
        let store = Store::read(&self.root)?;
        let situation = Situation {
            actor: &self.actor,
            board: &store.board,
            roles: &roles::read(&self.root)?,
            proposals: &store.proposals,
            resources: &store.resources,
        };
        let acceptance = review::acceptance(task, &situation);
        Ok(Decision::Review { task: task.clone(), report, acceptance })
    }

    /// Answer the question that was shown. `agreed` is the decision on a merge.
    pub fn answer_shown(
        &self,
        shown: &Task,
        text: &str,
        agreed: Option<bool>,
    ) -> Result<Change> {
        self.decide_on(shown, |situation| {
            question::answer(&shown.id, text, agreed, situation)
        })
    }

    /// Accept the work that was shown.
    pub fn accept_shown(&self, shown: &Task) -> Result<Change> {
        self.decide_on(shown, |situation| {
            review::accept(&shown.id, "accepted", "", situation)
        })
    }

    /// Accept the work that was shown although these checks failed.
    pub fn accept_despite(
        &self,
        shown: &Task,
        failed: &[TaskId],
        reason: &str,
    ) -> Result<Change> {
        self.decide_on(shown, |situation| {
            review::accept_despite(&shown.id, failed, reason, situation)
        })
    }

    /// Send the work that was shown back.
    pub fn send_shown_back(&self, shown: &Task, reason: &str) -> Result<Change> {
        self.decide_on(shown, |situation| {
            review::send_back(&shown.id, reason, situation)
        })
    }

    fn decide_on(
        &self,
        shown: &Task,
        decide: impl FnOnce(&Situation) -> Result<Change>,
    ) -> Result<Change> {
        self.perform(|situation| {
            check_unchanged(shown, situation.board)?;
            decide(situation)
        })
    }
}
