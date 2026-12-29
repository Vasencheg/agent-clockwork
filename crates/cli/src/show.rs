//! Print the board, one task, and what its work changes.
//!
//! Which parts are shown and in what order is decided here. How each of them looks is
//! in the `presenters` crate.

use std::path::Path;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use cwk_application::motor as motor_run;
use cwk_application::overview::Overview;
use cwk_application::task_details::TaskDetails;
use cwk_application::task_diff::{self, BranchChanges, TaskDiff};
use cwk_domain::archive::BoardFilter;
use cwk_domain::failure::{Failure, Result, fail};
use cwk_domain::names::TaskId;
use cwk_presenters::block::Block;
use cwk_presenters::{agent, board, calls, motor, proposals, refusal, task, theme};

use crate::console::Console;
use crate::interrupt;
use crate::screen::Screen;

/// How often a watched board is read.
const READ_TIME: Duration = Duration::from_secs(2);

/// How often it is looked whether the terminal has another size, or the watch ends.
const POLL_TIME: Duration = Duration::from_millis(100);

/// Print the board. Return whether all of it could be read.
pub fn show_board(
    console: &Console,
    root: &Path,
    filter: &BoardFilter,
) -> Result<bool> {
    let overview = Overview::read(root)?;
    for failure in overview.failures() {
        console.refuse(failure);
    }
    for part in [sections_of(&overview, filter), state_of(&overview, filter)].concat() {
        console.print(&part);
    }
    Ok(overview.failures().is_empty())
}

/// Keep the board on the screen until Ctrl+C.
pub fn watch_board(
    console: &Console,
    root: &Path,
    filter: &BoardFilter,
) -> Result<bool> {
    if !console.is_terminal() {
        return fail(
            "`cwk board --watch` needs a terminal. Without one use `cwk board`.",
        );
    }
    let is_ended = interrupt::stop_flag()?;
    let screen = Screen::open();
    while !is_ended.load(Ordering::SeqCst) {
        let page = page_of(root, filter);
        let start = Instant::now();
        let mut drawn_size = None;
        while start.elapsed() < READ_TIME && !is_ended.load(Ordering::SeqCst) {
            let size = Screen::size();
            if drawn_size != Some(size) {
                screen.draw(&page, size);
                drawn_size = Some(size);
            }
            thread::sleep(POLL_TIME);
        }
    }
    Ok(true)
}

/// Return the board for a screen that may be too low for it: its state comes first.
fn page_of(root: &Path, filter: &BoardFilter) -> Block {
    let title = format!(
        "{}  read every {} s, Ctrl+C ends",
        motor_run::time_of_day(),
        READ_TIME.as_secs()
    );
    let refused =
        |failure: &Failure| Block::Text(theme::refused(&refusal::for_person(failure)));
    let mut parts = vec![Block::Text(theme::quiet(&title))];
    match Overview::read(root) {
        // The next reading may succeed.
        Err(failure) => parts.push(refused(&failure)),
        Ok(overview) => {
            parts.extend(overview.failures().into_iter().map(refused));
            parts.extend(state_of(&overview, filter));
            parts.extend(sections_of(&overview, filter));
        }
    }
    Block::Group(parts)
}

/// Return the parts of the board that are asked for.
fn sections_of(overview: &Overview, filter: &BoardFilter) -> Vec<Block> {
    let mut parts = if filter.has_work { work_of(overview) } else { Vec::new() };
    let moves = &overview.last_moves;
    for archive in overview.archives(filter) {
        parts.push(board::as_archive(&archive, &moves.order, &moves.moments));
    }
    parts
}

/// Return the lines about the board: what is not shown, the folder, who runs.
fn state_of(overview: &Overview, filter: &BoardFilter) -> Vec<Block> {
    let mut lines = Vec::new();
    for (kind, count) in overview.not_shown(filter) {
        lines.push(board::as_hidden_count(kind, count));
    }
    if overview.note_count > 0 {
        lines.push(board::as_note_count(overview.note_count));
    }
    if let Ok(running) = &overview.running {
        if let Some(folder) = &running.shared_folder {
            let misplaced = &running.on_other_branches;
            lines.extend(board::as_folder(folder, misplaced, &overview.tasks));
        }
        lines.extend(running.worktrees.iter().map(board::as_worktree));
        lines.extend(board::as_unmerged(&running.accepted_unmerged));
        if let Some(room) = &running.room {
            lines.push(agent::as_room_line(room, overview.motor.is_some()));
        }
    }
    if !overview.is_in_git {
        lines.push(board::as_not_in_git());
    }
    lines.push(motor::as_status(overview.motor.as_ref()));
    lines.into_iter().map(Block::Text).collect()
}

/// Return what waits, the work, the queue and the proposals.
fn work_of(overview: &Overview) -> Vec<Block> {
    let empty = Default::default();
    let mut parts = Vec::new();
    let running = overview.running.as_ref().unwrap_or_else(|_| {
        parts.push(Block::Text(theme::warning(
            "What waits for you could not be read. Finished work is in cwk board \
             --finished",
        )));
        &empty
    });
    let (tasks, later) = (&overview.tasks, &overview.accepted_later);
    parts.extend(calls::as_sections(&running.calls, tasks, later));
    let without_branch = &running.without_branch;
    parts.push(board::as_work(
        &overview.in_work,
        tasks,
        &running.agents,
        without_branch,
    ));
    let plan = &running.start_plan;
    parts.extend(motor::as_next_in_line(plan, tasks, &running.paused));
    let mut lines = motor::as_shortages(plan);
    lines.extend(motor::as_worktree_waits(plan));
    // Those that need a decision are among the calls.
    let waiting =
        running.blockers.iter().filter(|(_, blocker)| !blocker.needs_decision());
    lines.extend(motor::as_branch_blockers(&waiting.collect::<Vec<_>>()));
    lines.extend(motor::as_role_faults(plan));
    parts.extend(lines.into_iter().map(Block::Text));
    if !overview.open_proposals.is_empty() {
        parts.push(proposals::as_section(&overview.open_proposals));
    }
    parts
}

/// Print the changes of a task. What git does not say goes to the other stream.
pub fn show_changes(
    console: &Console,
    root: &Path,
    id: &TaskId,
    only_names: bool,
) -> Result<bool> {
    let TaskDiff { changes, other_branches } = task_diff::read(root, id)?;
    let others = task::as_other_branches(&other_branches);
    match changes {
        Err(because) => {
            console.print_line(theme::note(&because));
            console.print_lines(others);
        }
        Ok(changes) => {
            let BranchChanges { branch, new_files, shared_with, .. } = &changes;
            let mut notes = task::as_changes_note(branch, new_files, shared_with);
            notes.extend(others);
            for note in notes {
                console.print_aside(note);
            }
            changes.print(only_names)?;
        }
    }
    Ok(true)
}

/// Print one task with everything that is kept about it. Return whether all of it
/// could be read.
pub fn show_task(console: &Console, root: &Path, id: &TaskId) -> Result<bool> {
    let details = TaskDetails::read(root, id)?;
    console.print(&task::as_panel(
        &details.task,
        &details.readiness,
        details.blocker.as_ref(),
        details.folder.as_deref(),
        &details.resources,
        &details.report,
    ));
    let steps = &details.task.steps;
    if !steps.is_empty() {
        let steps =
            steps.iter().map(|step| format!("{}  {}", step.commit, step.message));
        console.print(&task::as_entries("Done so far", steps.collect()));
    }
    if !details.evidence.is_empty() {
        let files = details.evidence.iter();
        let files = files.map(|file| {
            format!("{} ({})\n  {}", file.name, file.role, file.path.display())
        });
        console.print(&task::as_entries("Evidence", files.collect()));
    }
    if !details.proposals.is_empty() {
        console.print(&proposals::as_outcomes(&details.proposals));
    }
    if let Some(status) = &details.agent {
        console.print_line(agent::as_line(status));
    }
    for failure in &details.errors {
        console.refuse(failure);
    }
    Ok(details.errors.is_empty())
}
