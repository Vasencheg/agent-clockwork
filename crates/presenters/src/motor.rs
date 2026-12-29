//! What the motor would start and what it did start, what is next in line, and whether
//! it runs. The loop itself is in `application/src/motor.rs`.

use cwk_domain::board::Board;
use cwk_domain::branch_blocker::BranchBlocker;
use cwk_domain::change::Change;
use cwk_domain::failure::Result;
use cwk_domain::motor::MotorStatus;
use cwk_domain::names::TaskId;
use cwk_domain::pause::{HoldReason, PausedTask};
use cwk_domain::queue_order::QueueEntry;
use cwk_domain::resource::as_list;
use cwk_domain::stage::Stage;
use cwk_domain::start_plan::{ResourceWait, StartPlan};
use cwk_domain::task::Task;
use cwk_domain::worktree::keepers_text;

use crate::block::Block;
use crate::refusal;
use crate::text::Text;
use crate::theme::{
    ACTIVE, GOOD, WAITS, changed, note, quiet, refused, section, table, warning,
};

/// How many of the tasks that wait a board names.
const MAX_TASKS: usize = 3;

/// How many files are named in one line.
const MAX_FILES: usize = 3;

/// Said where ready work waits although this motor has a free slot.
pub const MACHINE_FULL: &str =
    "this machine has no free slot: all projects on it share them";

/// Show what would start, what is next in line, and what cannot start.
pub fn as_preview(plan: &StartPlan, board: &Board, paused: &[PausedTask]) -> Block {
    let mut parts = Vec::new();
    let starting: Vec<&Task> =
        plan.starting.iter().filter_map(|id| board.get(id)).collect();
    if !starting.is_empty() {
        let rows = starting.iter().map(|task| {
            let (id, role) = (task.id.to_string(), task.role.to_string());
            vec![Text::plain(id), Text::plain(role), Text::plain(&task.title)]
        });
        let table = table(&["task", "role", "title"], &[], rows.collect());
        parts.push(section("Starts now", Block::Table(table), ""));
    }
    if !plan.deferred.is_empty() {
        parts.push(as_queue(plan, board, paused, plan.deferred.len()));
    }
    let blockers: Vec<_> =
        plan.branch_blockers.iter().map(|(task, blocker)| (task, blocker)).collect();
    let mut lines = as_shortages(plan);
    lines.extend(as_worktree_waits(plan));
    lines.extend(as_branch_blockers(&blockers));
    lines.extend(as_role_faults(plan));
    parts.extend(lines.into_iter().map(Block::Text));
    if parts.is_empty() {
        parts.push(Block::Text(quiet("no task is waiting to start")));
    }
    Block::Group(parts)
}

/// Frame the next tasks in line for a board, if there are any.
pub fn as_next_in_line(
    plan: &StartPlan,
    board: &Board,
    paused: &[PausedTask],
) -> Option<Block> {
    let has_queue = !plan.deferred.is_empty();
    has_queue.then(|| as_queue(plan, board, paused, MAX_TASKS))
}

/// Frame the first tasks in line and why each is there.
fn as_queue(
    plan: &StartPlan,
    board: &Board,
    paused: &[PausedTask],
    shown: usize,
) -> Block {
    let entries = plan.deferred.iter().take(shown).enumerate();
    let rows = entries.map(|(index, entry)| {
        let number = Text::plain(format!("{}. {}", index + 1, entry.task));
        vec![number, Text::plain(order_reason(entry, board))]
    });
    let mut table = table(&["task", "why"], &[], rows.collect());
    table.heading_style = None;
    let mut parts = vec![Block::Table(table)];
    let hidden = plan.deferred.len().saturating_sub(shown);
    let mut lines = Vec::new();
    if hidden > 0 {
        lines.push(note(&format!("and {hidden} more")));
    }
    lines.extend(paused.iter().map(|task| warning(&slot_advice(task, board))));
    if plan.is_machine_full {
        lines.push(note(MACHINE_FULL));
    }
    parts.extend(lines.into_iter().map(Block::Text));
    let hint = if hidden > 0 { "cwk motor next" } else { "" };
    section("Next in line", Block::Group(parts), hint)
}

/// Return why the task has its place in the queue.
fn order_reason(entry: &QueueEntry, board: &Board) -> String {
    let QueueEntry { task, priority_source } = entry;
    let Some(source) = board.get(priority_source) else {
        return String::new();
    };
    let goal = board.top_of(source);
    let mut reasons = vec![goal.priority.as_text().to_string()];
    if goal.id != source.id {
        let started = if goal.stage == Stage::New { "" } else { ", already started" };
        reasons.push(format!("part of {}{started}", goal.id));
    }
    if priority_source != task {
        reasons.push(format!("{priority_source} waits for it"));
    }
    reasons.join(", ")
}

/// Return what frees the slot that a paused task holds.
fn slot_advice(paused: &PausedTask, board: &Board) -> String {
    let task = board.get(&paused.task);
    let is_stopped = task.is_some_and(|task| task.stopped_by.is_some());
    let state = if is_stopped { "is stopped" } else { "waits for an answer" };
    let held = match &paused.reason {
        HoldReason::UncommittedFiles(files) => {
            let named = files.iter().take(MAX_FILES).cloned().collect::<Vec<_>>();
            let rest = match files.len().saturating_sub(MAX_FILES) {
                0 => String::new(),
                rest => format!(" and {rest} more"),
            };
            format!("keeps the folder. Not committed: {}{rest}", named.join(", "))
        }
        HoldReason::AgentBusy => {
            "keeps its slot until its agent ends the turn".to_string()
        }
        HoldReason::UnreadableFolder if is_stopped => {
            "keeps its slot until it is lifted".to_string()
        }
        HoldReason::UnreadableFolder => "keeps its slot until then".to_string(),
    };
    format!("{} {state} and {held}", paused.task)
}

/// Return a line for each task that waits for a resource.
pub fn as_shortages(plan: &StartPlan) -> Vec<Text> {
    let as_line = |wait: &ResourceWait| {
        let text = format!("{} {}", wait.task, shortage_text(wait));
        if wait.needs_person() { warning(&text) } else { note(&text) }
    };
    plan.resource_waits.iter().map(as_line).collect()
}

/// Return what a ready task waits for, and who holds it.
pub fn shortage_text(wait: &ResourceWait) -> String {
    let resource = &wait.resource;
    if wait.is_undeclared {
        return format!("waits for {resource}, which is not declared any more");
    }
    if wait.held_by.is_empty() {
        return format!("waits for {resource}");
    }
    format!("waits for {resource}, held by {}", as_list(&wait.held_by))
}

/// Return a line for each of the first tasks that wait for a folder.
pub fn as_worktree_waits(plan: &StartPlan) -> Vec<Text> {
    let waits = plan.worktree_waits.iter().take(MAX_TASKS);
    let lines = waits.map(|wait| {
        let keepers = keepers_text(&wait.occupied);
        note(&format!("{} waits for a folder. {keepers}", wait.task))
    });
    lines.collect()
}

/// Say which tasks their branch holds up.
pub fn as_branch_blockers(blockers: &[(&TaskId, &BranchBlocker)]) -> Vec<Text> {
    let named = blockers.iter().take(MAX_TASKS);
    let mut lines: Vec<Text> = named
        .map(|(id, blocker)| note(&format!("{id} {}", blocker.as_text())))
        .collect();
    if blockers.len() > MAX_TASKS {
        let rest = blockers.len() - MAX_TASKS;
        lines.push(note(&format!("{rest} more wait because of their branch")));
    }
    lines
}

/// Say which tasks do not start because their role cannot work, and why.
pub fn as_role_faults(plan: &StartPlan) -> Vec<Text> {
    let faults = plan.role_faults.iter().take(MAX_TASKS);
    faults
        .map(|(id, fault)| warning(&format!("{id} does not start: {fault}")))
        .collect()
}

/// Say whether a motor runs, and with which settings.
pub fn as_status(motor: Option<&MotorStatus>) -> Text {
    match motor {
        None => Text::styled("○ ", WAITS)
            .and(Text::plain("no motor is running, so nothing starts by itself: "))
            .and(Text::styled("cwk motor start", ACTIVE)),
        Some(MotorStatus::SingleRound) => {
            Text::styled("● ", ACTIVE).and(Text::plain("a single round is running"))
        }
        Some(MotorStatus::Running { since, slots, interval }) => {
            let since: String = since.chars().take(19).collect();
            let since = since.replace('T', " ");
            Text::styled("● ", GOOD).and(Text::plain(format!(
                "the motor is running since {since}, slots: {slots}, a round every \
                 {interval} s"
            )))
        }
    }
}

/// Return a line for each task that was started, or why it was not.
pub fn as_started(outcomes: &[(TaskId, Result<Change>)]) -> Vec<Text> {
    let mut lines = Vec::new();
    for (id, outcome) in outcomes {
        match outcome {
            Err(failure) => {
                let because = refusal::for_person(failure);
                lines.push(refused(&format!("{id}  {because}")));
            }
            // The news of the task went to the agent in the room.
            Ok(change) if change.tasks.is_empty() => {
                lines.push(changed(&id.to_string(), "told in the room", ""));
            }
            // The goals above it began too, and got no agent.
            Ok(change) => lines.extend(change.tasks.first().map(|task| {
                changed(&task.id.to_string(), &task.role.to_string(), &task.title)
            })),
        }
    }
    lines
}

/// Return the line about a task whose agent was gone when the round began.
pub fn as_lost_agent(task: &Task) -> Text {
    let Task { id, agents_lost, stopped_by, .. } = task;
    if stopped_by.is_some() {
        return refused(&format!(
            "{id} stopped: its agent was lost {agents_lost} times. `cwk task show --id \
             {id}` says what to do."
        ));
    }
    warning(&format!("{id} back to new: its agent was gone."))
}
