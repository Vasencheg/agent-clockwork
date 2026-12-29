//! The tasks of a board as a tree in a table, and the lines beneath it.
//!
//! The width of the terminal decides the layout: where the columns do not fit, the
//! facts about a task share one. Nothing is cut off.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, FixedOffset};
use cwk_domain::agent_status::{AgentStatus, AgentStatuses};
use cwk_domain::archive::{Archive, ArchiveKind, position_in};
use cwk_domain::board::Board;
use cwk_domain::names::{BranchName, TaskId};
use cwk_domain::pause::FolderState;
use cwk_domain::question::Audience;
use cwk_domain::readiness::Readiness;
use cwk_domain::stage::Stage;
use cwk_domain::task::Task;
use cwk_domain::task_status::TaskStatus;
use cwk_domain::worktree::{OccupiedWorktree, Worktree};

use crate::block::Block;
use crate::text::{Style, Text};
use crate::theme::{
    ACTIVE, GOOD, QUIET, STRONG, WAITS, WRONG, empty_placeholder, note, section, table,
    warning,
};

/// How many contracts that a task waits for are named.
const MAX_CONTRACT_NAMES: usize = 2;

/// How many branches that are not merged are named.
const MAX_BRANCH_NAMES: usize = 5;

/// The width from which every fact about a task has a column of its own.
const MIN_WIDE_WIDTH: usize = 90;

/// The room that state and title need beside the names, which are never cut.
const MIN_TEXT_WIDTH: usize = 36;

/// Frame the work in progress. `without_branch` are the tasks that cannot commit.
pub fn as_work(
    shown: &Board,
    all: &Board,
    agents: &AgentStatuses,
    without_branch: &BTreeSet<TaskId>,
) -> Block {
    if shown.is_empty() {
        return section("In work", empty_placeholder(), "");
    }
    let mut rows = Vec::new();
    for TreeRow { task, guide, .. } in as_tree(shown, &[]) {
        let status = all.status(task, agents.get(&task.id));
        let mark = match status {
            TaskStatus::CheckFailed => ("✗", WRONG),
            TaskStatus::OutOfDate => ("!", WAITS),
            _ => mark_of(task.stage),
        };
        rows.push(Row {
            task: as_name(task, &guide, mark),
            role: Text::plain(task.role.to_string()),
            state: as_state(task, &status),
            branch: if without_branch.contains(&task.id) {
                Text::styled("no branch", WAITS)
            } else {
                as_branch(task, shown)
            },
            title: Text::plain(&task.title),
        });
    }
    section("In work", as_table(rows, "state"), "")
}

/// Frame work that is over: when it ended and, if it was abandoned, why.
pub fn as_archive(
    archive: &Archive,
    order: &[String],
    moments: &BTreeMap<String, DateTime<FixedOffset>>,
) -> Block {
    let title = match archive.kind {
        ArchiveKind::Finished => "Finished",
        ArchiveKind::Abandoned => "Abandoned",
    };
    if archive.tasks.is_empty() {
        return section(title, empty_placeholder(), "");
    }
    let mut rows = Vec::new();
    for TreeRow { task, guide, .. } in as_tree(&archive.tasks, order) {
        let ended = ended_on(task, moments).unwrap_or_default();
        let reason = task.reason_abandoned().lines().next().unwrap_or_default();
        let mut title = Text::plain(&task.title);
        if !reason.is_empty() {
            title = title.and(Text::styled(format!("\n{reason}"), QUIET));
        }
        rows.push(Row {
            task: as_name(task, &guide, mark_of(task.stage)),
            role: Text::plain(task.role.to_string()),
            state: Text::styled(ended, QUIET),
            branch: as_branch(task, &archive.tasks),
            title,
        });
    }
    let mut parts = vec![as_table(rows, "when")];
    if archive.omitted > 0 {
        parts.push(Block::Text(note(&format!(
            "{} older goals not shown: cwk board --{} --last {}",
            archive.omitted,
            archive.kind.as_text(),
            archive.goals
        ))));
    }
    section(title, Block::Group(parts), "")
}

/// Return the day on which the work ended, if that was recorded.
pub fn ended_on(
    task: &Task,
    moments: &BTreeMap<String, DateTime<FixedOffset>>,
) -> Option<String> {
    let moment = moments.get(&task.id.to_string())?;
    Some(moment.format("%Y-%m-%d").to_string())
}

/// What a row of the table says about one task.
struct Row {
    task: Text,
    role: Text,
    /// How the task stands, or when it ended.
    state: Text,
    branch: Text,
    title: Text,
}

/// Return the rows in as many columns as the terminal has room for.
fn as_table(rows: Vec<Row>, state: &str) -> Block {
    let widest = |cell: fn(&Row) -> &Text| {
        rows.iter().map(|row| cell(row).width()).max().unwrap_or(0) + 2
    };
    let names =
        widest(|row| &row.task) + widest(|row| &row.role) + widest(|row| &row.branch);
    let has_branches = rows.iter().any(|row| !row.branch.is_empty());
    let mut wide = Vec::new();
    let mut narrow = Vec::new();
    for row in rows {
        let mut cells = vec![row.task.clone(), row.role.clone(), row.state.clone()];
        if has_branches {
            cells.push(row.branch.clone());
        }
        cells.push(row.title.clone());
        wide.push(cells);

        let mut facts = row.role;
        if !row.state.is_empty() {
            facts = facts.and(Text::plain(", ")).and(row.state);
        }
        if !row.branch.is_empty() {
            facts = facts.and(Text::plain("\n")).and(row.branch);
        }
        narrow.push(vec![row.task, facts, row.title]);
    }
    let wide_headings: &[&str] = if has_branches {
        &["task", "role", state, "branch", "title"]
    } else {
        &["task", "role", state, "title"]
    };
    let facts = format!("role, {state}, branch");
    Block::Either {
        wide: table(wide_headings, &["role", "branch"], wide),
        narrow: table(&["task", &facts, "title"], &[], narrow),
        needed_width: MIN_WIDE_WIDTH.max(names + MIN_TEXT_WIDTH),
    }
}

fn mark_of(stage: Stage) -> (&'static str, Style) {
    match stage {
        Stage::New => ("○", QUIET),
        Stage::InProgress => ("●", ACTIVE),
        Stage::Fixed => ("✓", GOOD),
        Stage::Closed => ("✓", QUIET),
        Stage::Abandoned => ("⊘", QUIET),
    }
}

fn as_name(task: &Task, guide: &str, (mark, style): (&str, Style)) -> Text {
    Text::styled(guide, QUIET)
        .and(Text::styled(format!("{mark} "), style))
        .and(Text::plain(task.id.to_string()))
}

/// Return the branch where it begins. The work beneath is on the same one.
fn as_branch(task: &Task, board: &Board) -> Text {
    let above = board.parent_of(task).and_then(|parent| board.branch_of(parent));
    match &task.branch {
        Some(branch) if above != Some(branch) => {
            Text::styled(branch.to_string(), ACTIVE)
        }
        _ => Text::default(),
    }
}

/// Return how the task stands, or its stage when that says all.
fn as_state(task: &Task, status: &TaskStatus) -> Text {
    let is_begun = task.stage != Stage::New;
    match as_status(status) {
        None => Text::styled(task.stage.as_text(), mark_of(task.stage).1),
        Some(_) if is_begun && *status == TaskStatus::Open(Readiness::Ready) => {
            Text::styled(task.stage.as_text(), mark_of(task.stage).1)
        }
        Some(text) => text,
    }
}

/// Return a status in a few words, or `None` for work that ended well.
pub fn as_status(status: &TaskStatus) -> Option<Text> {
    Some(match status {
        TaskStatus::Ended => return None,
        TaskStatus::OutOfDate => Text::styled("out of date", WAITS),
        TaskStatus::CheckFailed => Text::styled("did not pass", WRONG),
        TaskStatus::Progress { finished, total } => {
            Text::styled(format!("{finished}/{total} handed over"), ACTIVE)
        }
        TaskStatus::Agent(agent) => as_agent_state(agent),
        TaskStatus::Open(readiness) => match readiness {
            Readiness::Ready => Text::styled("ready", GOOD),
            Readiness::Waiting(needed) => Text::styled(
                format!("waits for {}", first_names(needed, MAX_CONTRACT_NAMES)),
                QUIET,
            ),
            Readiness::Stranded(needed) => {
                let names = first_names(needed, MAX_CONTRACT_NAMES);
                Text::styled(format!("stranded, nothing will deliver {names}"), WRONG)
            }
            Readiness::Unpromised(needed) => {
                let names = first_names(needed, MAX_CONTRACT_NAMES);
                Text::styled(format!("unpromised, no task promises {names}"), WRONG)
            }
            Readiness::Stopped(_) => Text::styled("stopped", WAITS),
            Readiness::Asked(Audience::Person) => Text::styled("asked you", WAITS),
            Readiness::Asked(Audience::Role(role)) => {
                Text::styled(format!("asked {role}"), WAITS)
            }
        },
    })
}

fn as_agent_state(agent: &AgentStatus) -> Text {
    match agent {
        AgentStatus::Starting => Text::styled("starting", ACTIVE),
        AgentStatus::Working { .. } => Text::styled("working", ACTIVE),
        AgentStatus::Blocked { .. } => Text::styled("agent needs you", WAITS),
        AgentStatus::Faulted { .. } => Text::styled("agent failed", WRONG),
        AgentStatus::Idle { .. } => Text::styled("agent idle", WAITS),
        AgentStatus::Exited { .. }
        | AgentStatus::NotStarted
        | AgentStatus::Unreported { .. }
        | AgentStatus::Untracked { .. }
        | AgentStatus::Unreachable { .. } => Text::styled("no agent", WRONG),
    }
}

fn first_names<T: ToString>(items: &[T], limit: usize) -> String {
    let named: Vec<String> = items.iter().take(limit).map(T::to_string).collect();
    let named = named.join(", ");
    match items.len().checked_sub(limit) {
        None | Some(0) => named,
        Some(count) => format!("{named} and {count} more"),
    }
}

/// A task at its place in the tree.
pub struct TreeRow<'a> {
    pub task: &'a Task,
    /// How many tasks are above it.
    pub depth: usize,
    /// The lines that lead to it.
    pub guide: String,
}

/// Return the tasks with those beneath them after each. `order` names the trees that
/// come first; all others stand in the order of the work.
pub fn as_tree<'a>(board: &'a Board, order: &[String]) -> Vec<TreeRow<'a>> {
    let tops = board.tasks().filter(|task| board.parent_of(task).is_none());
    let mut tops = board.in_work_order(tops.collect());
    tops.sort_by_key(|task| position_in(order, &task.id));
    let mut tree = Vec::new();
    for task in tops {
        tree.push(TreeRow { task, depth: 0, guide: String::new() });
        add_beneath(board, task, 1, "", &mut tree);
    }
    // Tasks that name each other as parent have no top. They stay visible.
    for task in board.tasks() {
        if !tree.iter().any(|row| row.task.id == task.id) {
            tree.push(TreeRow { task, depth: 0, guide: String::new() });
        }
    }
    tree
}

fn add_beneath<'a>(
    board: &'a Board,
    parent: &Task,
    depth: usize,
    indent: &str,
    tree: &mut Vec<TreeRow<'a>>,
) {
    let children = board.in_work_order(board.children(&parent.id));
    for (index, task) in children.iter().enumerate() {
        let is_last = index + 1 == children.len();
        let (guide, below) =
            if is_last { ("└─ ", "   ") } else { ("├─ ", "│  ") };
        tree.push(TreeRow { task, depth, guide: format!("{indent}{guide}") });
        add_beneath(board, task, depth + 1, &format!("{indent}{below}"), tree);
    }
}

/// Say how many tasks are not shown and how to see them.
pub fn as_hidden_count(kind: ArchiveKind, count: usize) -> Text {
    let word = kind.as_text();
    note(&format!("{count} {word}: cwk board --{word}"))
}

/// Say how many notes the roles have.
pub fn as_note_count(count: usize) -> Text {
    let word = if count == 1 { "note" } else { "notes" };
    note(&format!("{count} {word}: cwk knowledge list"))
}

/// Say which branch the folder of the agents is on, and which work needs another.
pub fn as_folder(
    folder: &FolderState,
    misplaced: &[TaskId],
    board: &Board,
) -> Vec<Text> {
    let branch =
        folder.branch.as_ref().map_or("no branch".to_string(), ToString::to_string);
    let mut lines = vec![
        Text::styled("⎇ ", ACTIVE)
            .and(Text::plain("the folder of the agents is on "))
            .and(Text::styled(branch, STRONG)),
    ];
    for task in misplaced.iter().filter_map(|id| board.get(id)) {
        let own = board.folder_branch(task, &folder.base);
        let id = &task.id;
        lines.push(warning(&format!(
            "{id} is worked on in {own}, but the folder is not on it"
        )));
    }
    lines
}

/// Say which branches have accepted work and are not merged, if there are any.
pub fn as_unmerged(branches: &[BranchName]) -> Option<Text> {
    (!branches.is_empty()).then(|| warning(&describe_unmerged(branches)))
}

/// Say that nothing keeps the board but its folder.
pub fn as_not_in_git() -> Text {
    warning("the board is not in git: a deleted folder is lost. To keep it: cwk init")
}

/// Return which branches have accepted work and are not merged. One may have been
/// merged as another commit, so it is not said that its work is missing.
pub fn describe_unmerged(branches: &[BranchName]) -> String {
    let names = first_names(branches, MAX_BRANCH_NAMES);
    format!(
        "accepted, but not merged: {names}. Merge such a branch, or delete it if it is \
         not needed"
    )
}

/// Say for which branch a folder is, and what keeps it there.
pub fn as_worktree(occupied: &OccupiedWorktree) -> Text {
    let Worktree { name, branch, .. } = &occupied.worktree;
    Text::styled("⎇ ", ACTIVE)
        .and(Text::plain(format!("{name} is for ")))
        .and(Text::styled(branch.to_string(), STRONG))
        .and(Text::styled(format!("  {}", describe_keeper(occupied)), QUIET))
}

/// Return what keeps a folder, or that nothing does.
pub fn describe_keeper(occupied: &OccupiedWorktree) -> String {
    let keeper = occupied.reason_to_keep();
    keeper.unwrap_or_else(|| "is removed when another branch needs room".to_string())
}
