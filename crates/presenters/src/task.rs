//! One task in full: its state, its contracts, its question, report, commits and files.
//! Used by `cwk task show`; what an agent reads is in `ipc.rs`.

use std::collections::BTreeSet;
use std::path::Path;

use cwk_domain::board::Board;
use cwk_domain::branch_blocker::BranchBlocker;
use cwk_domain::contract::{Contract, ContractRef, Provenance};
use cwk_domain::names::BranchName;
use cwk_domain::question::{Audience, Question};
use cwk_domain::readiness::Readiness;
use cwk_domain::resource::ResourceMap;
use cwk_domain::stage::Priority;
use cwk_domain::task::{MAX_RETURNS, Task};

use crate::block::Block;
use crate::text::{Style, Text};
use crate::theme::{
    ACTIVE, GOOD, QUIET, WAITS, WRONG, empty_line, facts, panel, section,
};
use crate::{resources, theme};

/// Frame a task. `report` is that of the last handover, `folder` is where its branch is
/// open.
pub fn as_panel(
    task: &Task,
    readiness: &Readiness,
    blocker: Option<&BranchBlocker>,
    folder: Option<&Path>,
    resources: &ResourceMap,
    report: &str,
) -> Block {
    let mut rows: Vec<(&str, Block)> = Vec::new();
    let plain = |text: String| Block::Text(Text::plain(text));
    let styled = |text: String, style: Style| Block::Text(Text::styled(text, style));
    rows.push(("kind", plain(task.kind.as_text().to_string())));
    rows.push(("role", plain(task.role.to_string())));
    if let Some(creator) = &task.created_by {
        rows.push(("created by", plain(creator.to_string())));
    }
    rows.push(("stage", plain(task.stage.as_text().to_string())));
    if !task.stage.is_terminal() {
        rows.push((
            "state",
            match blocker {
                Some(blocker) => styled(blocker.as_text(), WAITS),
                None => Block::Text(as_readiness(readiness)),
            },
        ));
    }
    if task.sent_back > 0 {
        let count = task.sent_back;
        rows.push((
            "sent back",
            if task.stopped_by.is_some() {
                styled(format!("{count} times, and stopped"), WAITS)
            } else {
                styled(format!("{count} of {MAX_RETURNS} rounds"), WAITS)
            },
        ));
    }
    if task.priority != Priority::Normal {
        rows.push(("priority", styled(task.priority.as_text().to_string(), WAITS)));
    }
    if let Some(parent) = &task.parent {
        rows.push(("under", plain(parent.to_string())));
    }
    if let Some(branch) = &task.branch {
        rows.push(("branch", plain(branch.to_string())));
    }
    if let Some(folder) = folder {
        rows.push(("folder", plain(folder.display().to_string())));
    }
    rows.extend(
        task.provides.iter().map(|contract| ("gives", plain(as_promise(contract)))),
    );
    rows.extend(
        task.requires.iter().map(|needed| ("needs", plain(needed.to_string()))),
    );
    rows.extend(task.resources.iter().map(|taken| ("takes", plain(taken.to_string()))));
    for resource in task.resources.iter().filter_map(|id| resources.get(id)) {
        if !resource.description.is_empty() {
            let text = format!("- {}: {}", resource.id, resource.description);
            rows.push(("", styled(text, QUIET)));
        }
    }
    if let Some(halt) = &task.stopped_by {
        rows.push(("stopped", styled(halt.reason.clone(), WAITS)));
    }
    if let Some(question) = &task.question {
        add_question(question, &mut rows);
    }
    if !report.is_empty() {
        rows.push(("reported", Block::Markdown(report.to_string())));
    }
    let mut parts = vec![facts(rows)];
    if !task.brief.is_empty() {
        parts.extend([empty_line(), Block::Markdown(task.brief.clone())]);
    }
    panel(&task.id.to_string(), &task.title, parts, QUIET)
}

fn add_question(question: &Question, rows: &mut Vec<(&str, Block)>) {
    let statement = |by: String, style: Style, text: &str| {
        let by = Block::Text(Text::styled(format!("{by}:"), style));
        Block::Group(vec![by, Block::Markdown(text.to_string())])
    };
    let asked = match &question.audience {
        Audience::Person => "the person".to_string(),
        Audience::Role(role) => role.to_string(),
    };
    rows.push(("asked", statement(asked, ACTIVE, &question.text)));
    let Some(answer) = &question.answer else {
        return;
    };
    let author = answer
        .author
        .as_ref()
        .map_or("an unknown author".to_string(), ToString::to_string);
    rows.push(("answer", statement(author, GOOD, &answer.text)));
    if let Some(merge) = &question.merge {
        let decided = if answer.is_agreed { "agreed" } else { "refused" };
        rows.push(("merge", Block::Text(Text::plain(format!("{decided}: {merge}")))));
    }
}

/// Return the contract with the value delivered, or that it is still owed.
pub fn as_promise(contract: &Contract) -> String {
    let promised = format!("{} : {}", contract.name, contract.kind);
    match &contract.delivery {
        Some(delivery) => format!("{promised} = {}", delivery.value),
        None => format!("{promised}  [owed]"),
    }
}

/// Return what the task waits for.
pub fn as_readiness(readiness: &Readiness) -> Text {
    let names = |needed: &[ContractRef]| {
        let names: Vec<String> = needed.iter().map(ToString::to_string).collect();
        names.join(", ")
    };
    match readiness {
        Readiness::Ready => Text::styled("ready", GOOD),
        Readiness::Waiting(needed) => {
            Text::styled(format!("waiting on {}", names(needed)), QUIET)
        }
        Readiness::Stranded(needed) => Text::styled(
            format!("stranded: {} will not be delivered", names(needed)),
            WRONG,
        ),
        Readiness::Unpromised(needed) => Text::styled(
            format!("{} is not promised by any task", names(needed)),
            WRONG,
        ),
        Readiness::Stopped(kind) => {
            Text::styled(format!("stopped ({})", kind.as_text()), WAITS)
        }
        Readiness::Asked(Audience::Person) => {
            Text::styled("waiting for your answer", WAITS)
        }
        Readiness::Asked(Audience::Role(role)) => {
            Text::styled(format!("waiting for an answer from {role}"), WAITS)
        }
    }
}

/// Return the values that a prompt takes from a task.
pub fn prompt_values(
    task: &Task,
    board: &Board,
    resources: &ResourceMap,
) -> Vec<(&'static str, String)> {
    let author = task.created_by.as_ref().map(ToString::to_string);
    vec![
        ("TASK", task.id.to_string()),
        ("TITLE", task.title.clone()),
        ("KIND", task.kind.as_text().to_string()),
        ("PRIORITY", task.priority.as_text().to_string()),
        ("GIVEN_BY", author.unwrap_or_else(|| "an unknown author".to_string())),
        ("STAGE", task.stage.as_text().to_string()),
        ("BRIEF", brief_of(task).to_string()),
        ("NEEDS", needs_of(task, board)),
        ("GIVES", gives_of(task)),
        ("TAKES", resources::as_prompt_text(&task.resources, resources)),
        ("BRANCH", branch_text(task, board)),
        ("READINESS", as_readiness(&board.readiness(task)).as_plain()),
        ("ANSWER", answer_of(task)),
    ]
}

/// Return the description, or what to do without one.
pub fn brief_of(task: &Task) -> &str {
    match task.brief.trim() {
        "" => {
            "This task has no description. If the title and the contracts are not enough \
             to start, ask with `cwk-task-ask` instead of guessing."
        }
        brief => brief,
    }
}

/// Return what was delivered for the task and from where, and what is still missing.
pub fn needs_of(task: &Task, board: &Board) -> String {
    if task.requires.is_empty() {
        return "Nothing.".to_string();
    }
    let mut lines = Vec::new();
    for needed in &task.requires {
        let ContractRef { task: producer, name } = needed;
        let promise = board.get(producer).and_then(|producer| producer.promise(name));
        lines.push(match promise {
            None => format!("- `{needed}` — no task on the board promises this."),
            Some(Contract { delivery: None, .. }) => {
                format!("- `{name}` — promised by {producer} and not delivered yet.")
            }
            Some(Contract { kind, delivery: Some(delivery), .. }) => format!(
                "- `{name}` = {}\n  {kind}, from {producer}, {}",
                delivery.value,
                provenance_text(&delivery.provenance)
            ),
        });
    }
    lines.join("\n")
}

fn provenance_text(provenance: &Provenance) -> String {
    match provenance {
        Provenance::Code { source, commit } => {
            format!("made by code at {source}, commit {commit}")
        }
        Provenance::Hand { source } => format!("entered by hand, from {source}"),
        Provenance::Outside { source } => format!("from outside this board: {source}"),
    }
}

/// Return what the task promises, with the values it has delivered.
pub fn gives_of(task: &Task) -> String {
    if task.provides.is_empty() {
        return "Nothing. Say in the report what you did. If something should be \
                delivered here, ask with `cwk-task-ask`."
            .to_string();
    }
    let lines: Vec<String> = task
        .provides
        .iter()
        .map(|contract| format!("- {}", as_promise(contract)))
        .collect();
    lines.join("\n")
}

fn branch_text(task: &Task, board: &Board) -> String {
    match board.branch_of(task) {
        Some(branch) => format!("Work on branch `{branch}`. Commit only there."),
        None => "No branch is named for this work, so a checkpoint is refused. If the \
                 task needs a changed file, ask for a branch with `cwk-task-ask` before \
                 you change anything."
            .to_string(),
    }
}

/// Return the question on the task with its answer, or nothing while it has none.
fn answer_of(task: &Task) -> String {
    let answered = task
        .question
        .as_ref()
        .and_then(|question| Some((question, question.answer.as_ref()?)));
    let Some((question, answer)) = answered else {
        return String::new();
    };
    let decided = if answer.is_agreed { "agreed" } else { "refused" };
    let merge = question.merge.as_ref();
    let merge = merge.map(|merge| format!("\n\n**Merge {decided}: {merge}**"));
    format!(
        "## Question and answer\n\n**Asked:** {}\n\n**Answered by {}:** {}{}",
        question.text,
        answer.author_text(),
        answer.text,
        merge.unwrap_or_default()
    )
}

/// Say what is compared, and what of it is not of the task or is not printed.
pub fn as_changes_note(
    branch: &BranchName,
    new_files: &[String],
    shared_with: &[Task],
) -> Vec<Text> {
    let mut notes = vec![theme::note(&format!("changes on {branch}"))];
    if !shared_with.is_empty() {
        let others: Vec<String> = shared_with
            .iter()
            .map(|task| format!("{} \"{}\"", task.id, task.title))
            .collect();
        notes.push(theme::note(&format!("among them those of {}", others.join(", "))));
    }
    if !new_files.is_empty() {
        notes.push(theme::warning(&format!(
            "new files, not committed and not shown: {}",
            new_files.join(", ")
        )));
    }
    notes
}

/// Say where the parts are whose changes are not shown.
pub fn as_other_branches(branches: &BTreeSet<BranchName>) -> Vec<Text> {
    let note = |branch| theme::note(&format!("parts on {branch} are not among them"));
    branches.iter().map(note).collect()
}

/// Frame what the work left behind: its steps, and the files that were kept with it.
pub fn as_entries(title: &str, entries: Vec<String>) -> Block {
    let lines = entries.into_iter().map(|entry| Block::Text(Text::plain(entry)));
    section(title, Block::Group(lines.collect()), "")
}
