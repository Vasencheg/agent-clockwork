//! Which task starts first, and what each of the others waits for.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use std::collections::{BTreeMap, BTreeSet};

use cwk_domain::agent_status::{AgentStatus, AgentStatuses};
use cwk_domain::board::Board;
use cwk_domain::contract::ContractRef;
use cwk_domain::names::{BranchName, ContractName, ResourceId, RoleName, TaskId};
use cwk_domain::pause::{FolderState, HoldReason};
use cwk_domain::resource::{ExternalUsage, Resource, ResourceMap};
use cwk_domain::stage::{Priority, Stage};
use cwk_domain::start_plan::{StartConditions, StartPlan};
use cwk_domain::task::{Halt, HaltKind, Task};
use cwk_domain::worktree::{Worktree, WorktreePool, folder_name};

fn id(text: &str) -> TaskId {
    TaskId::new(text).unwrap()
}

fn branch(name: &str) -> BranchName {
    BranchName::new(name).unwrap()
}

/// Return a new task on a branch of its own.
fn task(name: &str, priority: Priority) -> Task {
    let task = Task::new(id(name), RoleName::new("dev").unwrap(), "Work");
    Task { priority, branch: Some(branch(&format!("feat/{name}"))), ..task }
}

fn part(name: &str, goal: &str, priority: Priority) -> Task {
    Task { parent: Some(id(goal)), branch: None, ..task(name, priority) }
}

fn need(producer: &str) -> ContractRef {
    ContractRef { task: id(producer), name: ContractName::new("code").unwrap() }
}

fn order(board: &Board) -> Vec<String> {
    let leaves: Vec<&Task> =
        board.tasks().filter(|task| board.is_leaf(&task.id)).collect();
    board.queue_of(&leaves).iter().map(|entry| entry.task.to_string()).collect()
}

/// What a plan is made from besides the board.
struct Given {
    declared: ResourceMap,
    slots: u64,
    external_usage: ExternalUsage,
    worktree_pool: Option<WorktreePool>,
    resuming: BTreeSet<TaskId>,
    released: BTreeSet<TaskId>,
}

/// Return the plan for a board. `change` sets what is not as usual: one slot, no
/// resources, and one folder that all share.
fn plan(board: &Board, change: impl FnOnce(&mut Given)) -> StartPlan {
    let mut given = Given {
        declared: ResourceMap::new(),
        slots: 1,
        external_usage: ExternalUsage::default(),
        worktree_pool: None,
        resuming: BTreeSet::new(),
        released: BTreeSet::new(),
    };
    change(&mut given);
    StartPlan::new(StartConditions {
        board,
        declared: &given.declared,
        slots: given.slots,
        external_usage: &given.external_usage,
        worktree_pool: given.worktree_pool,
        resuming: given.resuming,
        in_room: BTreeSet::new(),
        released: given.released,
        blockers: &BTreeMap::new(),
        role_faults: BTreeMap::new(),
    })
}

fn deferred(plan: &StartPlan) -> Vec<String> {
    plan.deferred.iter().map(|entry| entry.task.to_string()).collect()
}

/// Return the folders of the agents, one for each of these branches.
fn pool(limit: usize, branches: &[&str]) -> WorktreePool {
    let worktrees = branches.iter().map(|name| Worktree {
        name: folder_name(&branch(name), false),
        branch: branch(name),
        is_changed: Some(false),
        has_loose_commits: false,
        has_submodules: false,
        agent: None,
    });
    WorktreePool {
        base: branch("main"),
        limit,
        worktrees: worktrees.collect(),
        assigned_branches: BTreeSet::new(),
    }
}

#[test]
fn an_urgent_part_gets_ahead_only_within_its_goal() {
    let board = Board::new(vec![
        task("doo-1", Priority::Low),
        part("doo-2", "doo-1", Priority::Low),
        part("doo-3", "doo-1", Priority::Urgent),
        task("doo-4", Priority::Normal),
    ]);
    assert_eq!(order(&board), ["doo-4", "doo-3", "doo-2"]);
}

#[test]
fn a_task_has_the_place_of_the_first_that_waits_for_it() {
    let consumer =
        Task { requires: vec![need("doo-1")], ..task("doo-2", Priority::Urgent) };
    let board = Board::new(vec![
        task("doo-1", Priority::Low),
        consumer,
        task("doo-3", Priority::High),
    ]);
    let producer = board.get(&id("doo-1")).unwrap();
    let queue = board.queue_of(&[producer, board.get(&id("doo-3")).unwrap()]);
    assert_eq!(queue[0].task, id("doo-1"));
    assert_eq!(queue[0].priority_source, id("doo-2"));
}

#[test]
fn a_part_is_waited_for_by_way_of_its_goal() {
    let consumer =
        Task { requires: vec![need("doo-1")], ..task("doo-9", Priority::Urgent) };
    let board = Board::new(vec![
        task("doo-1", Priority::Low),
        part("doo-2", "doo-1", Priority::Low),
        task("doo-3", Priority::High),
        consumer,
    ]);
    let of = |name| board.get(&id(name)).unwrap();
    let queue = board.queue_of(&[of("doo-3"), of("doo-2")]);
    assert_eq!(queue[0].task, id("doo-2"));
    assert_eq!(queue[0].priority_source, id("doo-9"));
}

#[test]
fn a_goal_that_is_begun_goes_on_first() {
    let begun = Task { stage: Stage::InProgress, ..task("doo-5", Priority::Normal) };
    let board = Board::new(vec![
        task("doo-1", Priority::Normal),
        begun,
        part("doo-6", "doo-5", Priority::Normal),
    ]);
    assert_eq!(order(&board), ["doo-6", "doo-1"]);
}

#[test]
fn a_goal_is_not_started_itself() {
    let board = Board::new(vec![
        task("doo-1", Priority::Low),
        part("doo-2", "doo-1", Priority::Normal),
        task("doo-3", Priority::High),
    ]);
    let plan = plan(&board, |_| {});
    assert_eq!(plan.starting, [id("doo-3")]);
    assert_eq!(deferred(&plan), ["doo-2"]);
}

#[test]
fn one_agent_works_at_a_time_in_a_shared_folder() {
    let board = Board::new(vec![
        task("doo-1", Priority::Normal),
        task("doo-2", Priority::Normal),
    ]);
    let plan = plan(&board, |conditions| conditions.slots = 4);
    assert_eq!(plan.starting, [id("doo-1")]);
    assert!(!plan.is_machine_full);
}

#[test]
fn work_that_goes_on_comes_before_urgent_work() {
    let board =
        Board::new(vec![task("doo-1", Priority::Urgent), task("doo-2", Priority::Low)]);
    let plan = plan(&board, |conditions| conditions.resuming = [id("doo-2")].into());
    assert_eq!(plan.starting, [id("doo-2")]);
}

#[test]
fn a_task_without_its_bench_lets_the_next_one_go_first() {
    let bench = ResourceId::new("bench").unwrap();
    let measuring =
        Task { resources: vec![bench.clone()], ..task("doo-1", Priority::Urgent) };
    let board = Board::new(vec![measuring, task("doo-2", Priority::Low)]);
    let gone = plan(&board, |_| {});
    assert_eq!(gone.starting, [id("doo-2")]);
    assert!(
        gone.resource_waits[0].is_undeclared && gone.resource_waits[0].needs_person()
    );

    let description = String::new();
    let resource =
        Resource { id: bench.clone(), capacity: 1, description, is_of_machine: false };
    let declared = ResourceMap::from([(bench, resource)]);
    let free = plan(&board, |conditions| conditions.declared = declared);
    assert_eq!(free.starting, [id("doo-1")]);
}

#[test]
fn two_tasks_do_not_get_the_same_bench_at_once() {
    let bench = ResourceId::new("bench").unwrap();
    let measuring =
        |name| Task { resources: vec![bench.clone()], ..task(name, Priority::Normal) };
    let board = Board::new(vec![measuring("doo-1"), measuring("doo-2")]);
    let description = String::new();
    let resource =
        Resource { id: bench.clone(), capacity: 1, description, is_of_machine: false };
    let declared = ResourceMap::from([(bench.clone(), resource)]);
    let plan = plan(&board, |conditions| {
        conditions.declared = declared;
        conditions.slots = 2;
        conditions.worktree_pool = Some(pool(2, &[]));
    });
    assert_eq!(plan.starting, [id("doo-1")]);
    assert_eq!(plan.resource_waits[0].task, id("doo-2"));
    assert!(!plan.resource_waits[0].needs_person());
}

#[test]
fn other_projects_take_slots_of_the_machine() {
    let board = Board::new(vec![task("doo-1", Priority::Normal)]);
    let mut others = ExternalUsage { slots: 2, ..ExternalUsage::default() };
    others.slot_limit = Some(2);
    let plan = plan(&board, |conditions| conditions.external_usage = others);
    assert_eq!(deferred(&plan), ["doo-1"]);
    assert!(plan.is_machine_full);
}

#[test]
fn a_released_task_leaves_its_slot_to_another() {
    let paused = Task { stage: Stage::InProgress, ..task("doo-1", Priority::Normal) };
    let board = Board::new(vec![paused, task("doo-2", Priority::Normal)]);
    assert!(plan(&board, |_| {}).starting.is_empty());
    let plan = plan(&board, |conditions| conditions.released = [id("doo-1")].into());
    assert_eq!(plan.starting, [id("doo-2")]);
}

#[test]
fn two_agents_do_not_write_on_one_branch() {
    let same = |name| Task {
        branch: Some(branch("feat/door")),
        ..task(name, Priority::Normal)
    };
    let board = Board::new(vec![same("doo-1"), same("doo-2")]);
    let plan = plan(&board, |conditions| {
        conditions.slots = 2;
        conditions.worktree_pool = Some(pool(2, &[]));
    });
    assert_eq!(plan.starting, [id("doo-1")]);
    assert_eq!(deferred(&plan), ["doo-2"]);
}

#[test]
fn a_folder_that_nothing_keeps_makes_room() {
    let board = Board::new(vec![task("doo-1", Priority::Normal)]);
    let of_old_work = plan(&board, |conditions| {
        conditions.worktree_pool = Some(pool(1, &["feat/old"]))
    });
    assert_eq!(of_old_work.starting, [id("doo-1")]);

    let mut changed = pool(1, &["feat/old"]);
    changed.worktrees[0].is_changed = Some(true);
    let full = plan(&board, |conditions| conditions.worktree_pool = Some(changed));
    assert!(full.starting.is_empty());
    let keeper = full.worktree_waits[0].occupied[0].reason_to_keep().unwrap();
    assert_eq!(keeper, "files that are not committed");
}

#[test]
fn a_folder_is_given_away_once() {
    let board = Board::new(vec![
        task("doo-1", Priority::Normal),
        task("doo-2", Priority::Normal),
    ]);
    let plan = plan(&board, |conditions| {
        conditions.slots = 2;
        conditions.worktree_pool = Some(pool(1, &["feat/old"]));
    });
    assert_eq!(plan.starting, [id("doo-1")]);
    assert_eq!(plan.worktree_waits[0].task, id("doo-2"));
}

#[test]
fn a_folder_is_named_after_its_branch() {
    assert_eq!(folder_name(&branch("feat/door"), false), "feat-door");
    // The marks do not change, so that folders are found again.
    assert_eq!(folder_name(&branch("feat/door"), true), "feat-door-fe86");
    let long = format!("feat/{}", "long-name-".repeat(5));
    let name = folder_name(&branch(long.trim_end_matches('-')), false);
    assert_eq!(name, "feat-long-name-long-name-long-name-6de2");
}

/// Return the reason for which a stopped task keeps its slot.
fn reason(agent: AgentStatus, folder: Option<FolderState>) -> Option<HoldReason> {
    let halt = Halt { kind: HaltKind::Escalation, reason: "r".to_string() };
    let stopped = Task {
        stage: Stage::InProgress,
        stopped_by: Some(halt),
        ..task("doo-1", Priority::Normal)
    };
    let board = Board::new(vec![stopped]);
    let agents = AgentStatuses::from([(id("doo-1"), agent)]);
    let keeping = board.tasks_keeping_slots(&agents, |_| folder.clone());
    let is_released = board.released_tasks(&keeping).contains(&id("doo-1"));
    assert_eq!(is_released, keeping.is_empty());
    keeping.into_iter().next().map(|paused| paused.reason)
}

#[test]
fn a_stopped_task_keeps_its_slot_while_it_can_change_files() {
    let folder = |changed: &[&str]| {
        Some(FolderState {
            branch: Some(branch("feat/doo-1")),
            base: branch("main"),
            changed: changed.iter().map(ToString::to_string).collect(),
        })
    };
    let resting = || AgentStatus::Idle { turn: 1 };
    assert_eq!(reason(resting(), folder(&[])), None);
    let working = AgentStatus::Working { turn: 1 };
    assert_eq!(reason(working, folder(&[])), Some(HoldReason::AgentBusy));
    let files = HoldReason::UncommittedFiles(vec!["a.c".to_string()]);
    assert_eq!(reason(resting(), folder(&["a.c"])), Some(files));
    assert_eq!(reason(resting(), None), Some(HoldReason::UnreadableFolder));
}

#[test]
fn a_goal_gives_its_folder_to_the_work_at_any_depth_beneath_it() {
    let goal = Task {
        stage: Stage::InProgress,
        branch: Some(branch("feat/one")),
        ..task("doo-1", Priority::Normal)
    };
    let finished =
        Task { stage: Stage::Fixed, ..part("doo-2", "doo-1", Priority::Normal) };
    let deepest = Task {
        branch: Some(branch("feat/two")),
        ..part("doo-3", "doo-2", Priority::Normal)
    };
    let board = Board::new(vec![goal, finished, deepest]);
    let plan = plan(&board, |conditions| {
        conditions.slots = 2;
        conditions.worktree_pool = Some(pool(1, &["feat/one"]));
    });
    assert_eq!(plan.starting, [id("doo-3")]);
}
