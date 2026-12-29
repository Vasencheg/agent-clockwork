//! What the person decides on in `cwk answer`: a question, or finished work with the
//! report and with what stands in the way of accepting it. What the choices do is in
//! `cli/src/answering.rs`.

use cwk_domain::handoff::Acceptance;
use cwk_domain::task::Task;

use crate::block::Block;
use crate::task::as_promise;
use crate::text::Text;
use crate::theme::{ACTIVE, GOOD, WAITS, empty_line, panel, quiet, warning};

/// Return the question on a task, or an empty text if it has none.
pub fn question_text(task: &Task) -> &str {
    task.question.as_ref().map_or("", |question| question.text.trim())
}

/// Frame the question on a task.
pub fn as_question(task: &Task) -> Block {
    let mut parts = vec![Block::Markdown(question_text(task).to_string())];
    if let Some(merge) =
        task.question.as_ref().and_then(|question| question.merge.as_ref())
    {
        let line = Text::styled(format!("To be merged: {merge}"), ACTIVE);
        parts.extend([empty_line(), Block::Text(line)]);
    }
    if task.pending_question().is_none() {
        let line = warning("This was already answered. A new answer replaces it.");
        parts.extend([empty_line(), Block::Text(line)]);
    }
    let title = format!("{} asks about \"{}\"", task.role, task.title);
    panel(&task.id.to_string(), &title, parts, WAITS)
}

/// Frame finished work: what was delivered, the report, and what stands in the way.
pub fn as_result(task: &Task, report: &str, acceptance: &Acceptance) -> Block {
    let promises = task.provides.iter().map(as_promise);
    let promises = promises.map(|text| Block::Text(Text::plain(text)));
    let mut parts: Vec<Block> = promises.collect();
    let mut add = |part: Block| {
        if !parts.is_empty() {
            parts.push(empty_line());
        }
        parts.push(part);
    };
    if !report.is_empty() {
        add(Block::Markdown(report.to_string()));
    }
    let obstacle = obstacle_text(acceptance);
    if !obstacle.is_empty() {
        add(Block::Text(warning(&obstacle)));
    }
    if parts.is_empty() {
        parts.push(Block::Text(quiet("no report")));
    }
    let title = format!("{} finished \"{}\"", task.role, task.title);
    panel(&task.id.to_string(), &title, parts, GOOD)
}

/// Return what stands in the way of accepting, or an empty text.
pub fn obstacle_text(acceptance: &Acceptance) -> String {
    match acceptance {
        Acceptance::Allowed => String::new(),
        Acceptance::FailedChecks(failed) => {
            let failed: Vec<String> = failed.iter().map(ToString::to_string).collect();
            format!(
                "{} did not pass. To accept it all the same, write why.",
                failed.join(", ")
            )
        }
        Acceptance::UnacceptedProducers(producers) => {
            let named = producers.iter().map(|Task { id, title, .. }| {
                format!("{id} \"{title}\" (cwk answer --id {id})")
            });
            format!("Accept first: {}", named.collect::<Vec<_>>().join(", "))
        }
        Acceptance::Refused(failure) => failure.because.clone(),
    }
}

/// Return how accepting is offered, or `None` when it is impossible.
pub fn acceptance_choice(acceptance: &Acceptance) -> Option<&'static str> {
    match acceptance {
        Acceptance::Allowed => Some("accept"),
        Acceptance::FailedChecks(_) => Some("accept all the same"),
        Acceptance::UnacceptedProducers(_) | Acceptance::Refused(_) => None,
    }
}
