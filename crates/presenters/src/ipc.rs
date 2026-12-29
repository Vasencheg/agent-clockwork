//! The answers of `cwk ipc`, which an agent reads.
//!
//! Plain text, one fact to a line, nothing wrapped or cut: an agent pays for each
//! character and has no use for frames. The other modules are for the person.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, FixedOffset};
use cwk_domain::actor::Actor;
use cwk_domain::agent_status::{AgentStatus, AgentStatuses};
use cwk_domain::archive::{Archive, ArchiveKind};
use cwk_domain::board::Board;
use cwk_domain::branch_blocker::BranchBlocker;
use cwk_domain::call::{Call, CallReason, Recipient};
use cwk_domain::change::Change;
use cwk_domain::event::Event;
use cwk_domain::handoff::UnacceptedProducers;
use cwk_domain::names::{BranchName, RoleName, TaskId, TopicName};
use cwk_domain::pause::FolderState;
use cwk_domain::proposal::{Proposal, ProposalMap, Resolution};
use cwk_domain::question::Audience;
use cwk_domain::readiness::Readiness;
use cwk_domain::resource::{ExternalUsage, Resource, ResourceMap, as_list};
use cwk_domain::role::RoleMap;
use cwk_domain::stage::{Priority, Stage};
use cwk_domain::start_plan::StartPlan;
use cwk_domain::task::{MAX_RETURNS, Task};
use cwk_domain::task_status::TaskStatus;
use cwk_domain::worktree::OccupiedWorktree;

use crate::board::{
    TreeRow, as_status, as_tree, describe_keeper, describe_unmerged, ended_on,
};
use crate::help::{CommandHelp, Need, OptionHelp};
use crate::{agent, calls, change, motor, proposals, refusal, resources, task};

/// How the person is called in a text that every role reads.
const PERSON: &str = "the person";

/// Return a refusal as an agent reads it.
pub fn refusal(because: &str) -> String {
    format!("refused: {because}")
}

/// Return what could not be read while the command itself went through.
pub fn warning(because: &str) -> String {
    format!("warning: {because}")
}

/// Return what changed, and what happened because of it.
pub fn change(change: &Change) -> String {
    let mut lines = Vec::new();
    for Task { id, stage, title, .. } in &change.tasks {
        lines.push(format!("ok: {id} is {}: {title}", stage.as_text()));
    }
    for proposal in &change.proposals {
        let state = proposals::state_of(proposal).as_plain();
        lines.push(format!("ok: {}: {state}: {}", proposal.id, proposal.title));
    }
    for Resource { id, capacity, .. } in &change.resources {
        lines.push(format!("ok: {id}, {capacity} declared"));
    }
    lines.extend(change.events.iter().map(|event| match event {
        Event::StepTaken { step, .. } => {
            format!("- commit {}: {}", step.commit, step.message)
        }
        other => format!("- {}", change::describe(other, refusal::for_agent)),
    }));
    if lines.is_empty() { "ok".to_string() } else { lines.join("\n") }
}

/// What is said about one task.
pub struct TaskParts<'a> {
    pub task: &'a Task,
    pub board: &'a Board,
    pub readiness: &'a Readiness,
    pub blocker: Option<&'a BranchBlocker>,
    /// How its agent does, unless that agent is the reader.
    pub agent: Option<&'a AgentStatus>,
    pub resources: &'a ResourceMap,
    pub evidence: &'a [String],
    pub proposals: &'a [Proposal],
    /// The report of the last handover.
    pub report: &'a str,
}

/// Return one task in full, its description last.
pub fn task(parts: &TaskParts) -> String {
    let TaskParts { task, board, .. } = *parts;
    let author = task.created_by.as_ref().map(ToString::to_string);
    let mut lines = vec![
        format!("task: {}", task.id),
        format!("title: {}", task.title),
        format!("kind: {}", task.kind.as_text()),
        format!("role: {}", task.role),
        format!(
            "created by: {}",
            author.unwrap_or_else(|| "an unknown author".to_string())
        ),
        format!("stage: {}", task.stage.as_text()),
    ];
    lines.extend(state_lines(parts));
    if task.priority != Priority::Normal {
        lines.push(format!("priority: {}", task.priority.as_text()));
    }
    lines.extend(task.parent.as_ref().map(|parent| format!("parent: {parent}")));
    let branch = board.branch_of(task);
    lines.extend(branch.map(|branch| format!("branch: {branch}")));
    lines.extend(resource_lines(task, parts.resources));
    lines.extend(["".to_string(), "needs:".to_string(), task::needs_of(task, board)]);
    lines.extend(["".to_string(), "delivers:".to_string(), task::gives_of(task)]);
    lines.extend(question_lines(task));
    let steps = task.steps.iter();
    let steps = steps.map(|step| format!("{}  {}", step.commit, step.message));
    let proposals = parts.proposals.iter().map(proposal_line);
    add_list("commits:", steps.collect(), &mut lines);
    add_list("evidence:", parts.evidence.to_vec(), &mut lines);
    add_list("proposals:", proposals.collect(), &mut lines);
    if !parts.report.is_empty() {
        lines.push(format!("\nlast report:\n{}", parts.report));
    }
    lines.push(format!("\ndescription:\n{}", task::brief_of(task)));
    lines.join("\n")
}

fn state_lines(parts: &TaskParts) -> Vec<String> {
    let task = parts.task;
    let mut lines = Vec::new();
    if !task.stage.is_terminal() {
        let state = match parts.readiness {
            Readiness::Asked(Audience::Person) => {
                "waiting for an answer from the person".to_string()
            }
            other => task::as_readiness(other).as_plain(),
        };
        let blocker = parts.blocker.map(|blocker| format!(", {}", blocker.as_text()));
        lines.push(format!("state: {state}{}", blocker.unwrap_or_default()));
    }
    let agent = parts.agent.map(agent::describe);
    lines.extend(agent.map(|text| format!("agent: {text}")));
    if let Some(halt) = &task.stopped_by {
        lines.push(format!("stopped because: {}", halt.reason));
    }
    if task.sent_back > 0 {
        lines.push(format!("sent back: {} of {MAX_RETURNS} times", task.sent_back));
    }
    lines
}

fn resource_lines(task: &Task, declared: &ResourceMap) -> Vec<String> {
    let mut lines = Vec::new();
    if !task.resources.is_empty() {
        let names: Vec<String> =
            task.resources.iter().map(ToString::to_string).collect();
        lines.push(format!("resources: {}", names.join(", ")));
        let known = task.resources.iter().filter_map(|id| declared.get(id));
        let described = known.filter(|resource| !resource.description.is_empty());
        lines.extend(
            described.map(|known| format!("- {}: {}", known.id, known.description)),
        );
    }
    let untaken = resources::as_untaken(&task.resources, declared);
    if !untaken.is_empty() && !task.stage.is_terminal() {
        lines.push(format!("resources this task must not touch:\n{untaken}"));
    }
    lines
}

fn question_lines(task: &Task) -> Vec<String> {
    let Some(question) = &task.question else {
        return Vec::new();
    };
    let asked = match &question.audience {
        Audience::Person => PERSON.to_string(),
        Audience::Role(role) => role.to_string(),
    };
    let mut lines = vec![format!("\nquestion to {asked}:\n{}", question.text)];
    if let Some(answer) = &question.answer {
        lines.push(format!("\nanswer from {}:\n{}", answer.author_text(), answer.text));
    }
    lines
}

/// Add a heading with its items, if there are any.
fn add_list(heading: &str, items: Vec<String>, lines: &mut Vec<String>) {
    if !items.is_empty() {
        lines.push(format!("\n{heading}"));
        lines.extend(items.into_iter().map(|item| format!("- {item}")));
    }
}

/// What is said about the board.
pub struct BoardParts<'a> {
    pub tasks: &'a Board,
    /// The unfinished work, or `None` if only what is over was asked for.
    pub in_work: Option<&'a Board>,
    pub agents: &'a AgentStatuses,
    /// What waits, or `None` if that could not be read.
    pub calls: Option<&'a [Call]>,
    pub accepted_later: &'a [UnacceptedProducers],
    pub open_proposals: &'a [Proposal],
    pub has_motor: bool,
    pub plan: &'a StartPlan,
    pub blockers: &'a BTreeMap<TaskId, BranchBlocker>,
    pub shared_folder: Option<&'a FolderState>,
    pub on_other_branches: &'a [TaskId],
    pub without_branch: &'a BTreeSet<TaskId>,
    pub worktrees: &'a [OccupiedWorktree],
    /// Branches with accepted work whose commits are not in the main one.
    pub accepted_unmerged: &'a [BranchName],
    pub archives: &'a [Archive],
    /// Which task moved last, the latest first, and when.
    pub order: &'a [String],
    pub moments: &'a BTreeMap<String, DateTime<FixedOffset>>,
    /// How many tasks are over and not among the archives.
    pub hidden: &'a [(ArchiveKind, usize)],
}

/// Return the board: what waits, for whom, and the work that goes on.
///
/// The text is the same for every reader, so who has to act is named.
pub fn board(parts: &BoardParts) -> String {
    let archives: Vec<String> =
        parts.archives.iter().map(|kind| archive(kind, parts)).collect();
    let Some(in_work) = parts.in_work else {
        return archives.join("\n\n");
    };
    let motor = match parts.has_motor {
        true => "motor: running",
        false => {
            "motor: not running, so no task starts by itself. The person starts it"
        }
    };
    let mut lines = vec![motor.to_string()];
    lines.extend(folder_lines(parts));
    lines.push(String::new());
    lines.extend(waiting_lines(parts));
    lines.push("in work:".to_string());
    for TreeRow { task, depth, .. } in as_tree(in_work, &[]) {
        let branch = task.branch.as_ref().map(|branch| format!(", branch {branch}"));
        let has_no_branch = parts.without_branch.contains(&task.id);
        lines.push(format!(
            "{}- {} {}, {}{}{}: {}",
            "  ".repeat(depth),
            task.id,
            task.role,
            state_of(task, parts),
            branch.unwrap_or_default(),
            if has_no_branch { ", no branch" } else { "" },
            task.title
        ));
    }
    if in_work.is_empty() {
        lines.push("nothing".to_string());
    }
    lines.extend(archives.into_iter().map(|archive| format!("\n{archive}")));
    if !parts.hidden.is_empty() {
        lines.push(String::new());
    }
    for (kind, count) in parts.hidden {
        lines.push(format!("{} and not shown: {count}", kind.as_text()));
    }
    lines.join("\n")
}

/// Return the branch the shared folder is on and the work that needs another, or the
/// folder of each branch. Then come the branches that are left to be merged.
fn folder_lines(parts: &BoardParts) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(folder) = parts.shared_folder {
        let branch = folder.branch.as_ref().map(ToString::to_string);
        let branch = branch.unwrap_or_else(|| "no branch".to_string());
        lines.push(format!("folder of the agents: on {branch}"));
        for task in parts.on_other_branches.iter().filter_map(|id| parts.tasks.get(id))
        {
            let own = parts.tasks.folder_branch(task, &folder.base);
            lines.push(format!(
                "- {} is worked on in {own}, but the folder is not on it",
                task.id
            ));
        }
    }
    for occupied in parts.worktrees {
        let (name, branch) = (&occupied.worktree.name, &occupied.worktree.branch);
        let keeper = describe_keeper(occupied);
        lines.push(format!("folder {name}: for {branch}, {keeper}"));
    }
    if !parts.accepted_unmerged.is_empty() {
        lines.push(describe_unmerged(parts.accepted_unmerged));
    }
    lines
}

/// Return what waits, by who has to act, the person first.
fn waiting_lines(parts: &BoardParts) -> Vec<String> {
    let mut lines = Vec::new();
    if parts.calls.is_none() {
        lines.push("what waits, and for whom: could not be read\n".to_string());
    }
    let calls = parts.calls.unwrap_or_default();
    let mut recipients: Vec<&Recipient> = Vec::new();
    for call in calls {
        if !recipients.contains(&&call.recipient) {
            recipients.push(&call.recipient);
        }
    }
    recipients.sort_by_key(|recipient| **recipient != Recipient::Person);
    for recipient in recipients {
        let name = match recipient {
            Recipient::Person => PERSON.to_string(),
            other => calls::describe_recipient(other),
        };
        lines.push(format!("waiting for {name}:"));
        let own = calls.iter().filter(|call| call.recipient == *recipient);
        lines.extend(call_lines(&own.collect::<Vec<_>>(), parts.tasks));
        lines.push(String::new());
    }
    if !parts.accepted_later.is_empty() {
        lines.push("finished, accepted later:".to_string());
        let later = parts.accepted_later.iter();
        lines.extend(
            later.map(|call| format!("- {}", calls::describe_later(call, parts.tasks))),
        );
        lines.push(String::new());
    }
    let is_called = |proposal: &&Proposal| {
        calls.iter().any(|call| call.proposal.as_ref() == Some(&proposal.id))
    };
    let mut filed =
        parts.open_proposals.iter().filter(|proposal| !is_called(proposal)).peekable();
    if filed.peek().is_some() {
        lines.push("proposals not decided:".to_string());
        lines.extend(
            filed.map(|proposal| format!("- {}", proposals::as_line(proposal))),
        );
        lines.push(String::new());
    }
    lines
}

/// Return the calls to one recipient. All finished tasks share one next step.
fn call_lines(calls: &[&Call], tasks: &Board) -> Vec<String> {
    let (finished, others): (Vec<&Call>, Vec<&Call>) =
        calls.iter().partition(|call| call.reason == CallReason::ToAccept);
    let mut lines = Vec::new();
    for call in others {
        lines.push(format!("- {}", calls::as_whole_sentence(call)));
        lines.push(format!("  next: {}", calls::next_step(call)));
    }
    let ids: Vec<&TaskId> =
        finished.iter().filter_map(|call| call.task.as_ref()).collect();
    for id in &ids {
        let title = tasks.get(id).map(|task| format!(": {}", task.title));
        let title = title.unwrap_or_default();
        lines.push(format!("- {id} is finished and waits to be accepted{title}"));
    }
    if let (Some(call), Some(last)) = (finished.last(), ids.last()) {
        let id = if ids.len() > 1 { "<id>".to_string() } else { last.to_string() };
        lines.push(format!("  next: {}", calls::next_step_on(call, &id)));
    }
    lines
}

/// Return how a task stands, and what it waits for by name.
fn state_of(task: &Task, parts: &BoardParts) -> String {
    let stage = task.stage.as_text();
    let status = parts.tasks.status(task, parts.agents.get(&task.id));
    let text = match &status {
        TaskStatus::Open(Readiness::Asked(Audience::Person)) => {
            "asked the person".to_string()
        }
        TaskStatus::Agent(AgentStatus::Blocked { .. }) => {
            "its agent waits for the person".to_string()
        }
        other => match as_status(other) {
            Some(text) => text.as_plain(),
            None => return stage.to_string(),
        },
    };
    if task.stage.is_terminal() {
        return format!("{stage}, {text}");
    }
    match status {
        TaskStatus::Open(Readiness::Ready) if task.stage != Stage::New => {
            stage.to_string()
        }
        TaskStatus::Open(Readiness::Ready) => match why_not_started(&task.id, parts) {
            Some(reason) => format!("{text}, {reason}"),
            None => text,
        },
        // It was started and keeps its slot.
        TaskStatus::Open(_) if task.stage != Stage::New => format!("{stage}, {text}"),
        _ => text,
    }
}

/// Return what a ready task still waits for, if the motor does not start it now.
fn why_not_started(id: &TaskId, parts: &BoardParts) -> Option<String> {
    let plan = parts.plan;
    if let Some(wait) = plan.resource_waits.iter().find(|wait| wait.task == *id) {
        return Some(motor::shortage_text(wait));
    }
    if let Some((_, fault)) = plan.role_faults.iter().find(|(task, _)| task == id) {
        return Some(format!("does not start: {fault}"));
    }
    if let Some(blocker) = parts.blockers.get(id) {
        return Some(blocker.as_text());
    }
    if plan.worktree_waits.iter().any(|wait| wait.task == *id) {
        return Some("waits for a folder".to_string());
    }
    let is_deferred = plan.deferred.iter().any(|entry| entry.task == *id);
    is_deferred.then(|| match plan.is_machine_full {
        true => format!("waits for its turn: {}", motor::MACHINE_FULL),
        false => "waits for its turn".to_string(),
    })
}

/// Return work that is over: when it ended and, if it was abandoned, why.
fn archive(archive: &Archive, parts: &BoardParts) -> String {
    let mut lines = vec![format!("{}, the latest first:", archive.kind.as_text())];
    for TreeRow { task, depth, .. } in as_tree(&archive.tasks, parts.order) {
        let indent = "  ".repeat(depth);
        let day = ended_on(task, parts.moments).map(|day| format!(" {day}"));
        lines.push(format!(
            "{indent}- {} {}, {}{}: {}",
            task.id,
            task.role,
            task.stage.as_text(),
            day.unwrap_or_default(),
            task.title
        ));
        let reason: Vec<&str> = task.reason_abandoned().split_whitespace().collect();
        if !reason.is_empty() {
            lines.push(format!("{indent}  because: {}", reason.join(" ")));
        }
    }
    if archive.tasks.is_empty() {
        lines.push("nothing".to_string());
    }
    if archive.omitted > 0 {
        lines.push(format!("{} older goals not shown", archive.omitted));
    }
    lines.join("\n")
}

/// Return every proposal on a line, the undecided first.
pub fn proposals(proposals: &ProposalMap) -> String {
    let mut ordered: Vec<&Proposal> = proposals.values().collect();
    ordered.sort_by_key(|proposal| proposal.resolution != Resolution::Open);
    let lines =
        ordered.into_iter().map(|proposal| format!("- {}", proposal_line(proposal)));
    or_else(lines.collect(), "none")
}

fn proposal_line(proposal: &Proposal) -> String {
    let state = proposals::state_of(proposal).as_plain();
    format!("{}: {state}", proposals::as_line(proposal))
}

/// Return one proposal in full.
pub fn proposal(proposal: &Proposal) -> String {
    let Proposal { id, title, author, task, why, .. } = proposal;
    let task = task.as_ref().map(|task| format!("\ntask: {task}"));
    let state = proposals::state_of(proposal).as_plain();
    let why = if why.is_empty() { "not said" } else { why };
    format!(
        "proposal: {id}\ntitle: {title}\nby: {author}{}\nstate: {state}\n\nwhy:\n{why}",
        task.unwrap_or_default()
    )
}

/// Return the declared resources, and who holds each.
pub fn resources(
    declared: &ResourceMap,
    board: &Board,
    external_usage: &ExternalUsage,
) -> String {
    let as_line = |resource: &Resource| {
        let Resource { id, capacity, description, is_of_machine } = resource;
        let free = board.free_capacity(resource, external_usage);
        let mut line = format!("- {id}: {free} of {capacity} free");
        if *is_of_machine {
            line.push_str(", shared by all projects");
        }
        let holders = board.holders(id, external_usage);
        if !holders.is_empty() {
            line.push_str(&format!(", held by {}", as_list(&holders)));
        }
        if !description.is_empty() {
            line.push_str(&format!("\n  {description}"));
        }
        line
    };
    or_else(declared.values().map(as_line).collect(), "none are declared")
}

/// Return each role and what it is for.
pub fn roles(roles: &RoleMap) -> String {
    let lines = roles.iter().map(|(name, role)| match role.description.as_str() {
        "" => format!("- {name}: no description"),
        description => format!("- {name}: {description}"),
    });
    or_else(lines.collect(), "none")
}

/// Say that the file of a role can be used, and what it names and was not found.
pub fn checked_role(name: &RoleName, warnings: &[String]) -> String {
    if warnings.is_empty() {
        return format!(
            "the file of the role {name} is right: all that it names exists"
        );
    }
    let warnings = warnings.iter().map(|because| warning(because));
    let lines = [format!("the role {name} can be used")].into_iter().chain(warnings);
    lines.collect::<Vec<_>>().join("\n")
}

/// Return the topics of the notes of each role, and files that name no topic.
pub fn notes(
    topics: &BTreeMap<RoleName, Vec<TopicName>>,
    misnamed: &[String],
) -> String {
    let mut lines = Vec::new();
    for (role, topics) in topics.iter().filter(|(_, topics)| !topics.is_empty()) {
        let topics: Vec<String> = topics.iter().map(ToString::to_string).collect();
        lines.push(format!("- {role}: {}", topics.join(", ")));
    }
    lines.extend(misnamed.iter().map(|name| {
        format!(
            "- {name}: not a topic name. Rename the file to small letters, digits, hyphens and \
             underscores."
        )
    }));
    or_else(lines, "there are no notes yet")
}

fn or_else(lines: Vec<String>, empty: &str) -> String {
    if lines.is_empty() { empty.to_string() } else { lines.join("\n") }
}

/// Return who the reader is and what they may run. `terminal` is the task or the room
/// that the reader works on.
pub fn own_commands(
    actor: &Actor,
    terminal: Option<&str>,
    commands: &[CommandHelp],
) -> String {
    let who = match actor {
        Actor::Agent(role) => role.to_string(),
        Actor::Person(_) => "a person".to_string(),
    };
    let is_room = |name: &&str| name.starts_with("room-");
    let place = match terminal {
        None => String::new(),
        Some(_) if terminal.as_ref().is_some_and(is_room) => " in the room".to_string(),
        Some(task) => format!(" on {task}"),
    };
    let mut lines = vec![format!("You are {who}{place}.\n")];
    lines.extend(commands.iter().map(with_summary));
    lines.push(
        "\nA long text is given as `-` and piped in: cwk ipc task hand-off --report - < \
         report.md"
            .to_string(),
    );
    if terminal.is_some_and(|name| !is_room(&name)) {
        lines.push("--id may be left out for your own task.".to_string());
    }
    lines.join("\n")
}

/// Return the commands of a subject, those of a role that plans apart.
pub fn subject(of_agents: &[CommandHelp], of_planners: &[CommandHelp]) -> String {
    let mut lines: Vec<String> = of_agents.iter().map(with_summary).collect();
    if !of_planners.is_empty() {
        lines.push("For a role that plans:".to_string());
        lines.extend(of_planners.iter().map(with_summary));
    }
    lines.join("\n")
}

fn with_summary(command: &CommandHelp) -> String {
    format!("{}\n  {}", usage(command), command.summary)
}

/// Return one command with what each of its options is for.
pub fn command(command: &CommandHelp) -> String {
    let mut lines = vec![with_summary(command), String::new()];
    for option in &command.options {
        lines.push(format!("{}: {}", typed_form(option), option.summary));
    }
    lines.join("\n")
}

/// Return one command with its options, on one line.
pub fn usage(command: &CommandHelp) -> String {
    let mut words = vec![command.name.clone()];
    let mut texts = Vec::new();
    for option in &command.options {
        // An agent acts in the role that it was started in.
        if option.name.as_deref() == Some("--as") {
            continue;
        }
        let typed = typed_form(option);
        if option.name.is_none() {
            texts.push(typed);
        } else if let Some(before) = words.last_mut()
            && (option.is_alternative
                || option.need == Need::OneIsNeeded && before.starts_with('('))
        {
            let end = before.pop().unwrap_or_default();
            before.push_str(&format!(" | {typed}{end}"));
        } else {
            words.push(match option.need {
                Need::Needed => typed,
                Need::OneIsNeeded => format!("({typed})"),
                Need::Optional => format!("[{typed}]"),
            });
        }
    }
    words.extend(texts);
    words.join(" ")
}

/// Return an option as it is typed: `--kind {task,review}`, or `title` for a text
/// without a name.
fn typed_form(option: &OptionHelp) -> String {
    match &option.name {
        None => option.typed_form().to_lowercase(),
        Some(name) if !option.choices.is_empty() => {
            format!("{name} {{{}}}", option.choices.join(","))
        }
        Some(_) => option.typed_form(),
    }
}
