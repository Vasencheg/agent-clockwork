//! How a task changes: to another stage, stopped and let go on, asked about and
//! answered.
//!
//! Each change returns the task as it is then and what is told of it. The task that it
//! was made from stays as it is.

use crate::actor::Actor;
use crate::contract::{Contract, ContractRef, Delivery};
use crate::event::Event;
use crate::failure::{Failure, Remedy, Result, fail};
use crate::names::{BranchName, ContractName};
use crate::question::{Answer, Audience, MergeRequest, Question};
use crate::stage::{Priority, Stage};
use crate::task::{Halt, Task};

/// A task after a change, and what is told of it.
#[derive(Debug, Clone)]
pub struct TaskChange {
    pub task: Task,
    pub events: Vec<Event>,
}

impl TaskChange {
    fn new(task: Task, event: Event) -> TaskChange {
        TaskChange { task, events: vec![event] }
    }
}

/// What a planner changes about a task that no agent has begun.
#[derive(Debug, Clone, Default)]
pub struct TaskEdit {
    /// The new brief, in place of the old one.
    pub brief: Option<String>,
    pub added_needs: Vec<ContractRef>,
    pub removed_needs: Vec<ContractRef>,
}

impl Task {
    /// Move the task to another stage. `reason` is why finished work comes back or is
    /// given up, and is added to the brief. Work that comes back delivers nothing any
    /// more.
    pub fn moved(
        &self,
        target: Stage,
        report: &str,
        reason: &str,
    ) -> Result<TaskChange> {
        self.stage.check_move(target, report, reason)?;
        let is_owed = |contract: &&Contract| !contract.is_met();
        let mut owed: Vec<String> = self
            .provides
            .iter()
            .filter(is_owed)
            .map(|contract| contract.name.to_string())
            .collect();
        if target.publishes() && !owed.is_empty() {
            owed.sort();
            return fail(format!(
                "{} has not delivered {}. Deliver them, or abandon the task: entering {} \
                 tells other tasks that they are ready.",
                self.id,
                owed.join(", "),
                target.as_text()
            ));
        }
        let mut task = Task { stage: target, ..self.clone() };
        if !reason.is_empty() {
            let is_abandoned = target == Stage::Abandoned;
            let heading = if is_abandoned { "given up" } else { "returned" };
            task.brief = brief_with(&self.brief, reason, heading);
        }
        let mut events = Vec::new();
        if self.stage.is_terminal() && !target.is_terminal() {
            for contract in &mut task.provides {
                if contract.delivery.take().is_some() {
                    events.push(Event::ContractWithdrawn {
                        contract: ContractRef {
                            task: self.id.clone(),
                            name: contract.name.clone(),
                        },
                        reason: reason.to_string(),
                    });
                }
            }
            task.questions_to_person = 0;
            // The consent to a merge was given for the work as it was.
            if self.asks_to_merge() {
                task.question = None;
            }
        }
        events.push(Event::TaskMoved {
            task: self.id.clone(),
            before: self.stage,
            after: target,
            report: report.to_string(),
        });
        Ok(TaskChange { task, events })
    }

    /// Give the task up. The reason of a stop is kept in the brief.
    pub fn abandoned(&self, reason: &str) -> Result<TaskChange> {
        let mut task = self.clone();
        if let Some(halt) = task.stopped_by.take() {
            task.brief = brief_with(&self.brief, &halt.reason, "stopped");
        }
        task.moved(Stage::Abandoned, "", reason)
    }

    /// Stop the task. It keeps its stage.
    pub fn halted(&self, halt: Halt) -> TaskChange {
        let event = Event::TaskHalted { task: self.id.clone(), halt: halt.clone() };
        TaskChange::new(Task { stopped_by: Some(halt), ..self.clone() }, event)
    }

    /// Let a stopped task go on in the stage it was stopped in.
    pub fn lifted(&self) -> TaskChange {
        let event = Event::TaskLifted { task: self.id.clone() };
        TaskChange::new(Task { stopped_by: None, ..self.clone() }, event)
    }

    /// Put a question on the task. `reaches_person` is also true where a role was named
    /// that no planner above has.
    pub fn asked(
        &self,
        text: &str,
        audience: Audience,
        merge: Option<MergeRequest>,
        reaches_person: bool,
    ) -> Result<TaskChange> {
        if self.stage.is_terminal() {
            return fail(format!(
                "{} is {}, so no one would answer a question on it.",
                self.id,
                self.stage.as_text()
            ));
        }
        if self.pending_question().is_some() {
            return fail(format!(
                "{} already has an open question. Wait for the answer before you ask \
                 another.",
                self.id
            ));
        }
        let event =
            Event::QuestionAsked { task: self.id.clone(), audience: audience.clone() };
        let question =
            Question { text: text.to_string(), audience, merge, answer: None }
                .checked()?;
        let task = Task {
            question: Some(question),
            questions_to_person: self.questions_to_person + u64::from(reaches_person),
            ..self.clone()
        };
        Ok(TaskChange::new(task, event))
    }

    /// Answer the question on the task, or replace its answer. `agreed` is the decision
    /// where a merge is asked for.
    pub fn answered(
        &self,
        text: &str,
        author: &Actor,
        agreed: Option<bool>,
    ) -> Result<TaskChange> {
        let question = self.question.clone().filter(|_| !self.stage.is_terminal());
        let Some(question) = question else {
            return fail(format!("{} has no question to answer.", self.id));
        };
        if self.asks_to_merge() && agreed.is_none() {
            let because =
                format!("{} asks whether to merge, so answer yes or no.", self.id);
            return Err(Failure::new(because).with(Remedy::ReadAgain(self.id.clone())));
        }
        if !self.asks_to_merge() && agreed.is_some() {
            let because = format!(
                "{} does not ask whether to merge, so answer in words.",
                self.id
            );
            return Err(Failure::new(because).with(Remedy::ReadAgain(self.id.clone())));
        }
        let answer = Answer {
            text: text.to_string(),
            author: Some(author.clone()),
            is_agreed: agreed.unwrap_or(false),
        };
        let question = Question { answer: Some(answer), ..question }.checked()?;
        let event =
            Event::QuestionAnswered { task: self.id.clone(), author: author.clone() };
        Ok(TaskChange::new(Task { question: Some(question), ..self.clone() }, event))
    }

    /// Return the task with a value for one of its promises.
    pub fn with_delivery(&self, name: &ContractName, delivery: Delivery) -> Task {
        let mut task = self.clone();
        for contract in
            task.provides.iter_mut().filter(|contract| contract.name == *name)
        {
            contract.delivery = Some(delivery.clone());
        }
        task
    }

    /// Give the task a branch, or another name for the one it has.
    pub fn with_branch(&self, branch: &BranchName) -> Result<TaskChange> {
        if self.stage.is_terminal() {
            return fail(format!(
                "{} is {}, so its branch is not changed.",
                self.id,
                self.stage.as_text()
            ));
        }
        if self.branch.as_ref() == Some(branch) {
            return fail(format!("{} is on branch {branch} already.", self.id));
        }
        let event = Event::BranchNamed {
            task: self.id.clone(),
            before: self.branch.clone(),
            after: branch.clone(),
        };
        let task = Task { branch: Some(branch.clone()), ..self.clone() };
        Ok(TaskChange::new(task, event))
    }

    /// Give the task another priority.
    pub fn prioritised(&self, priority: Priority) -> Result<TaskChange> {
        if priority == self.priority {
            return fail(format!("{} is already {}.", self.id, priority.as_text()));
        }
        if self.stage.is_terminal() {
            return fail(format!(
                "{} is {}, so its priority no longer matters.",
                self.id,
                self.stage.as_text()
            ));
        }
        let event = Event::PriorityChanged {
            task: self.id.clone(),
            before: self.priority,
            after: priority,
        };
        Ok(TaskChange::new(Task { priority, ..self.clone() }, event))
    }

    /// Change what the task asks for. An agent that has begun works by what it was
    /// told, so then it is too late.
    pub fn edited(&self, edit: TaskEdit) -> Result<TaskChange> {
        if self.was_begun() {
            return fail(format!(
                "{} was begun already, and only a task that no agent has begun can be \
                 edited.",
                self.id
            ));
        }
        if edit.brief.as_ref().is_some_and(|brief| brief.trim().is_empty()) {
            return fail(
                "a description cannot be empty. Leave it out to keep the old one.",
            );
        }
        let mut task = self.clone();
        for needed in &edit.removed_needs {
            if !task.requires.contains(needed) {
                return fail(format!("{} does not need {needed}.", self.id));
            }
            task.requires.retain(|other| other != needed);
        }
        for needed in &edit.added_needs {
            if task.requires.contains(needed) {
                return fail(format!("{} needs {needed} already.", self.id));
            }
            task.requires.push(needed.clone());
        }
        task.brief = edit.brief.unwrap_or(task.brief);
        let is_rewritten = task.brief != self.brief;
        let is_needed = |needed| task.requires.contains(needed);
        let has_same_needs = task.requires.len() == self.requires.len()
            && self.requires.iter().all(is_needed);
        if !is_rewritten && has_same_needs {
            return fail(format!(
                "{} stays as it is. Give another description, or what it needs.",
                self.id
            ));
        }
        let event = Event::TaskEdited {
            task: self.id.clone(),
            old_brief: is_rewritten.then(|| self.brief.clone()),
            added_needs: edit.added_needs,
            removed_needs: edit.removed_needs,
        };
        Ok(TaskChange::new(task.checked()?, event))
    }

    /// Return whether its agent has something to go on with that it had not `before`:
    /// an answer, the end of a stop, or work that came back.
    pub fn was_unblocked(&self, before: &Task) -> bool {
        self.can_continue()
            && (self.question != before.question
                || (before.stopped_by.is_some() && self.stopped_by.is_none())
                || before.stage.is_terminal())
    }
}

/// Return the brief with a note beneath it. It has no date: the journal has that.
fn brief_with(brief: &str, note: &str, heading: &str) -> String {
    let note = format!("\u{2014} {heading}: {}", note.trim());
    let brief = brief.trim_end();
    if brief.is_empty() { note } else { format!("{brief}\n\n{note}") }
}
