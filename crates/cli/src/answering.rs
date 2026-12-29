//! `cwk answer`: lead the person through all that waits for their decision.
//!
//! Shows one question or finished task after another, and records each decision at
//! once. A longer text is written in the editor of the person.

use std::io::{self, Write};
use std::process;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cwk_application::actions::Actions;
use cwk_application::decisions::Decision;
use cwk_domain::actor::Actor;
use cwk_domain::change::Change;
use cwk_domain::failure::{Failure, Result, fail};
use cwk_domain::handoff::Acceptance;
use cwk_domain::names::TaskId;
use cwk_domain::task::Task;
use cwk_presenters::text::Text;
use cwk_presenters::{calls, change, decision, theme};

use crate::arguments::Arguments;
use crate::console::Console;
use crate::editor::Draft;
use crate::interrupt::on_interrupt;
use crate::{acting, editor, show};

/// Go through what waits for the person, or decide on the one task that they named.
/// Return whether no decision was refused.
pub fn answer(console: &Console, arguments: &Arguments) -> Result<bool> {
    let actions = acting::actions(arguments)?;
    if let Actor::Agent(_) = actions.actor {
        return fail(
            "only the person who was asked can use this. An agent answers with `cwk \
             task answer`.",
        );
    }
    let named = arguments.text("id").map(TaskId::new).transpose()?;
    if !console.is_interactive() {
        return fail(
            "`cwk answer` needs a terminal. Without one use `cwk task answer`, `cwk \
             task accept` or `cwk task send-back`.",
        );
    }
    let dialog = Dialog::begin(console, &actions)?;
    let goes_on = match &named {
        Some(id) => {
            let Some(decision) = actions.decision_on(id)? else {
                return fail(format!(
                    "{id} has no question to answer and no result to accept."
                ));
            };
            dialog.decide(id, Some(decision))?
        }
        None => dialog.walk()?,
    };
    if let Next::Stop = goes_on {
        console.print_line(stopped());
    }
    Ok(!dialog.has_refusal())
}

fn stopped() -> Text {
    theme::note("stopped. The rest still waits: cwk board")
}

/// What the person wants after a task.
enum Next {
    GoOn,
    Stop,
}

/// What was typed at a choice.
enum Choice {
    /// One of the letters that were offered.
    Letter(char),
    /// Nothing is decided on this task.
    Leave(Next),
}

/// The talk with the person at the terminal.
struct Dialog<'a> {
    console: &'a Console,
    actions: &'a Actions,
    state: Arc<DialogState>,
}

/// What Ctrl-C has to know, which comes at any time.
#[derive(Default)]
struct DialogState {
    /// Whether another program has the terminal, which gets the Ctrl-C too.
    is_used_by_other_program: AtomicBool,
    has_refusal: AtomicBool,
}

impl<'a> Dialog<'a> {
    /// Begin, and from now on let Ctrl-C end the talk as `q` does.
    fn begin(console: &'a Console, actions: &'a Actions) -> Result<Dialog<'a>> {
        let state = Arc::new(DialogState::default());
        let seen = Arc::clone(&state);
        on_interrupt(move || {
            if !seen.is_used_by_other_program.load(Ordering::SeqCst) {
                println!();
                Console::new().print_line(stopped());
                process::exit(i32::from(seen.has_refusal.load(Ordering::SeqCst)));
            }
        })?;
        Ok(Dialog { console, actions, state })
    }

    fn has_refusal(&self) -> bool {
        self.state.has_refusal.load(Ordering::SeqCst)
    }

    fn walk(&self) -> Result<Next> {
        let waiting = self.actions.tasks_to_decide()?;
        if waiting.is_empty() {
            let line = "no questions and no finished work for you.";
            self.console.print_line(theme::success(line));
        }
        for id in waiting {
            // Read again: an agent can change it during the walk.
            let decision = self.actions.waiting_decision_on(&id)?;
            if let Next::Stop = self.decide(&id, decision)? {
                return Ok(Next::Stop);
            }
        }
        Ok(Next::GoOn)
    }

    /// Show one task, and do what the person decides.
    fn decide(&self, id: &TaskId, decision: Option<Decision>) -> Result<Next> {
        match decision {
            Some(Decision::Answer(task)) => self.answer(&task),
            Some(Decision::Review { task, report, acceptance }) => {
                self.review(&task, &report, &acceptance)
            }
            Some(Decision::AcceptOtherFirst { unaccepted, board }) => {
                let line = calls::describe_later(&unaccepted, &board);
                self.console.print_line(theme::note(&line));
                Ok(Next::GoOn)
            }
            None => {
                let line =
                    format!("{id} does not wait for this decision any more: cwk board");
                self.console.print_line(theme::note(&line));
                Ok(Next::GoOn)
            }
        }
    }

    fn answer(&self, task: &Task) -> Result<Next> {
        self.console.print(&decision::as_question(task));
        if self.actions.terminal_of(&task.id).is_ok() {
            let line = format!("to talk with the agent: cwk room --id {}", task.id);
            self.console.print_line(theme::note(&line));
        }
        let asks_to_merge = task.asks_to_merge();
        let choice = if asks_to_merge {
            let no = "no, with a reason in your editor";
            self.choose_by_changes(task, &[('a', "yes, merge it"), ('b', no)])?
        } else {
            self.choose(&[('a', "answer in your editor")])?
        };
        let letter = match choice {
            Choice::Letter(letter) => letter,
            Choice::Leave(next) => return Ok(next),
        };
        if asks_to_merge && letter == 'a' {
            self.finish(self.actions.answer_shown(task, "", Some(true)));
        } else if let Some(draft) = self.write(decision::question_text(task)) {
            let is_agreed = if asks_to_merge { Some(false) } else { None };
            let outcome = self.actions.answer_shown(task, &draft.text, is_agreed);
            self.finish_draft(draft, outcome);
        }
        Ok(Next::GoOn)
    }

    fn review(
        &self,
        task: &Task,
        report: &str,
        acceptance: &Acceptance,
    ) -> Result<Next> {
        self.console.print(&decision::as_result(task, report, acceptance));
        let mut choices = Vec::new();
        if let Some(accept) = decision::acceptance_choice(acceptance) {
            choices.push(('a', accept));
        }
        choices.push(('b', "send back, with a reason in your editor"));
        let letter = match self.choose_by_changes(task, &choices)? {
            Choice::Letter(letter) => letter,
            Choice::Leave(next) => return Ok(next),
        };
        if letter == 'b' {
            if let Some(draft) = self.write(report) {
                let outcome = self.actions.send_shown_back(task, &draft.text);
                self.finish_draft(draft, outcome);
            }
        } else if let Acceptance::FailedChecks(failed) = acceptance {
            if let Some(draft) = self.write(&decision::obstacle_text(acceptance)) {
                let outcome = self.actions.accept_despite(task, failed, &draft.text);
                self.finish_draft(draft, outcome);
            }
        } else {
            self.finish(self.actions.accept_shown(task));
        }
        Ok(Next::GoOn)
    }

    /// Offer the changes of the task too, and ask again after they were shown.
    fn choose_by_changes(
        &self,
        task: &Task,
        choices: &[(char, &str)],
    ) -> Result<Choice> {
        let choices = [choices, &[('d', "see the changes")]].concat();
        loop {
            let choice = self.choose(&choices)?;
            let Choice::Letter('d') = choice else {
                return Ok(choice);
            };
            let root = &self.actions.root;
            let shown = self.while_other_program_runs(|| {
                show::show_changes(self.console, root, &task.id, false)
            });
            if let Err(failure) = shown {
                self.console.refuse(&failure);
            }
        }
    }

    /// Ask for one of the letters until one of them is typed.
    fn choose(&self, choices: &[(char, &str)]) -> Result<Choice> {
        let offered: Vec<String> =
            choices.iter().map(|(letter, name)| format!("[{letter}] {name}")).collect();
        loop {
            print!("\n{}  [Enter] skip  [q] stop: ", offered.join("  "));
            let mut typed = String::new();
            let read =
                io::stdout().flush().and_then(|()| io::stdin().read_line(&mut typed));
            let count = read.map_err(|error| {
                Failure::new(format!("what is typed cannot be read: {error}"))
            })?;
            let typed = typed.trim().to_lowercase();
            if count == 0 || typed == "q" {
                return Ok(Choice::Leave(Next::Stop));
            }
            if typed.is_empty() {
                self.skip();
                return Ok(Choice::Leave(Next::GoOn));
            }
            let chosen = choices.iter().find(|(letter, _)| typed == letter.to_string());
            if let Some((letter, _)) = chosen {
                return Ok(Choice::Letter(*letter));
            }
            let line = format!("'{typed}' is not one of them.");
            self.console.print_aside(theme::refused(&line));
        }
    }

    /// Return the text that the person writes in their editor, or `None` without one.
    fn write(&self, note: &str) -> Option<Draft> {
        match self.while_other_program_runs(|| editor::write(note)) {
            Ok(Some(draft)) => return Some(draft),
            Ok(None) => self.skip(),
            Err(failure) => self.refuse(&failure),
        }
        None
    }

    /// Print what came of a decision with a text. A text that was refused is kept.
    fn finish_draft(&self, draft: Draft, outcome: Result<Change>) {
        if self.finish(outcome) {
            draft.discard();
        } else {
            let line = format!("your text is kept in {}", draft.path.display());
            self.console.print_aside(theme::note(&line));
        }
    }

    /// Print what came of a decision. Return whether it was recorded.
    fn finish(&self, outcome: Result<Change>) -> bool {
        match outcome {
            Ok(changed) => {
                self.console.print_lines(change::as_lines(&changed));
                true
            }
            Err(failure) => {
                self.refuse(&failure);
                false
            }
        }
    }

    fn refuse(&self, failure: &Failure) {
        self.state.has_refusal.store(true, Ordering::SeqCst);
        self.console.refuse(failure);
    }

    fn skip(&self) {
        self.console.print_line(theme::note("skipped, it still waits."));
    }

    /// Let another program have the terminal.
    fn while_other_program_runs<T>(&self, run: impl FnOnce() -> T) -> T {
        self.state.is_used_by_other_program.store(true, Ordering::SeqCst);
        let result = run();
        self.state.is_used_by_other_program.store(false, Ordering::SeqCst);
        result
    }
}
