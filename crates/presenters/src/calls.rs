//! Who has to act on what, and with which command. A call has other words in a notice,
//! on the board and for an agent, because each has other room for it.

use std::path::Path;

use cwk_domain::board::Board;
use cwk_domain::call::{Call, CallReason, Recipient};
use cwk_domain::failure::Failure;
use cwk_domain::handoff::UnacceptedProducers;
use cwk_domain::motor::MotorFault;
use cwk_domain::names::RoleName;

use crate::block::Block;
use crate::refusal;
use crate::text::Text;
use crate::theme::{GOOD, QUIET, WAITS, bordered_section, note, section, table};

/// The longest question shown away from its task.
const MAX_QUESTION_LENGTH: usize = 300;

/// The longest first line of a text shown away from its task.
const MAX_LINE_LENGTH: usize = 140;

/// Frame what waits for the person, then what waits for a planner.
pub fn as_sections(
    calls: &[Call],
    board: &Board,
    accepted_later: &[UnacceptedProducers],
) -> Vec<Block> {
    let (mut of_person, of_planner): (Vec<&Call>, Vec<&Call>) =
        calls.iter().partition(|call| call.recipient == Recipient::Person);
    of_person.sort_by_key(|call| match call.reason {
        CallReason::Asked => 0,
        CallReason::ToAccept => 2,
        _ => 1,
    });
    let mut apart: Vec<&UnacceptedProducers> = accepted_later.iter().collect();
    let mut sections = Vec::new();
    if !of_person.is_empty() {
        let mut rows = Vec::new();
        for call in &of_person {
            rows.push(as_row(call, board));
            if call.reason == CallReason::ToAccept {
                let (under, others) = apart
                    .into_iter()
                    .partition(|later| later.goals.first() == call.task.as_ref());
                apart = others;
                for later in Vec::<&UnacceptedProducers>::into_iter(under) {
                    let text = note(&describe_later(later, board));
                    rows.push(vec![Text::default(), Text::default(), text]);
                }
            }
        }
        let mut rows = table(&["task", "from", "what"], &[], rows);
        rows.heading_style = None;
        let has_decision = of_person.iter().any(|call| {
            matches!(call.reason, CallReason::Asked | CallReason::ToAccept)
        });
        let hint = if has_decision { "cwk answer" } else { "" };
        sections.push(bordered_section(
            "Waiting for you",
            Block::Table(rows),
            hint,
            WAITS,
        ));
    }
    if !apart.is_empty() {
        let lines = apart.iter().map(|later| describe_later(later, board));
        sections.push(section("Finished, accepted later", as_lines(lines), ""));
    }
    if !of_planner.is_empty() {
        let lines = of_planner.iter().map(|call| {
            format!("• {}: {}", describe_recipient(&call.recipient), as_sentence(call))
        });
        sections.push(section("Waiting for the planner", as_lines(lines), ""));
    }
    sections
}

fn as_lines(lines: impl Iterator<Item = String>) -> Block {
    Block::Group(lines.map(|line| Block::Text(Text::plain(line))).collect())
}

/// Return finished work and what has to be accepted before it.
pub fn describe_later(later: &UnacceptedProducers, board: &Board) -> String {
    let title = board.get(&later.task).map_or("", |task| &task.title);
    let goals: Vec<String> = later.goals.iter().map(ToString::to_string).collect();
    format!("{}  {title}: after {}", later.task, goals.join(", "))
}

/// Return the name of who has to act.
pub fn describe_recipient(recipient: &Recipient) -> String {
    match recipient {
        Recipient::Person => "you".to_string(),
        Recipient::Planner { task, role } => format!("{role} on {task}"),
        Recipient::Room { role } => format!("{role} in the room"),
    }
}

/// Return the row of a call: a mark with the task, its role, and what is to be done.
fn as_row(call: &Call, board: &Board) -> Vec<Text> {
    let task = call.task.as_ref().and_then(|id| board.get(id));
    let role = task.map(|task| task.role.to_string()).unwrap_or_default();
    let (mark, style, message) = match (call.reason, task) {
        (CallReason::Asked, Some(_)) => {
            ("? ", WAITS, Text::plain(first_line(&call.detail)))
        }
        (CallReason::ToAccept, Some(task)) => {
            let parts = board.descendants(&task.id).len();
            let parts =
                if parts > 1 { format!("  {parts} parts") } else { String::new() };
            ("✓ ", GOOD, Text::plain(&task.title).and(Text::styled(parts, QUIET)))
        }
        _ => {
            let sentence = Text::styled(as_sentence(call), WAITS);
            ("! ", WAITS, sentence.and(Text::plain(format!("\n{}", next_step(call)))))
        }
    };
    let task = task.map(|task| task.id.to_string());
    let subject = task.or(call.proposal.as_ref().map(ToString::to_string));
    let subject = Text::plain(subject.unwrap_or_default());
    vec![Text::styled(mark, style).and(subject), Text::plain(role), message]
}

/// Return a call as a sentence with the whole question or reason.
pub fn as_whole_sentence(call: &Call) -> String {
    with_detail(call, &call.detail)
}

/// Return a call as a sentence. A long question is cut: it is on the task.
pub fn as_sentence(call: &Call) -> String {
    let detail = if call.recipient == Recipient::Person {
        first_line(&call.detail)
    } else if call.detail.chars().count() <= MAX_QUESTION_LENGTH {
        call.detail.clone()
    } else {
        let start: String = call.detail.chars().take(MAX_QUESTION_LENGTH).collect();
        format!("{start}… (the rest is on the task)")
    };
    with_detail(call, &detail)
}

/// Return what a notice on the desktop says: what is so, and under it what to do.
/// `role` is that of the task.
pub fn as_notice(call: &Call, role: Option<&RoleName>) -> String {
    let detail = first_line(&call.detail);
    let step = match call.reason {
        CallReason::ToAccept => {
            call.task.as_ref().map(|id| format!("cwk answer --id {id}"))
        }
        _ => None,
    };
    let step = step.unwrap_or_else(|| next_step(call));
    let role = role.map(ToString::to_string).unwrap_or_default();
    if call.reason == CallReason::Asked {
        return format!("{role} asks you: {detail}\n{step}");
    }
    let owner = if role.is_empty() { role } else { format!("{role}'s work ") };
    let detail = if detail.is_empty() { detail } else { format!(": {detail}") };
    format!("{owner}{}{detail}\n{step}", subject_of(call))
}

/// Return what an agent is told about a call, and under it what to do.
pub fn as_message(call: &Call) -> String {
    format!("{}\n  {}", as_sentence(call), next_step(call))
}

/// Return the notice about a fault of the motor. `log` is where it writes, if that is
/// not a terminal.
pub fn as_motor_fault(
    fault: MotorFault,
    failure: &Failure,
    log: Option<&Path>,
) -> String {
    let because = refusal::for_person(failure);
    let because = first_line(&because);
    let sentence = match fault {
        MotorFault::NoRound => {
            format!("the motor cannot run a round, so nothing starts: {because}")
        }
        MotorFault::FailedStep => {
            format!("a part of each round of the motor fails: {because}")
        }
        MotorFault::AgentLeft => because.to_string(),
    };
    let place = match log {
        Some(log) => log.display().to_string(),
        None => "the terminal of the motor".to_string(),
    };
    format!("{sentence}\nSee: {place}")
}

/// Return what is so: with a task, or with a proposal that has none.
fn subject_of(call: &Call) -> String {
    match &call.task {
        Some(task) => format!("{task} {}", call.reason.as_text()),
        None => "a proposal was filed".to_string(),
    }
}

fn with_detail(call: &Call, detail: &str) -> String {
    let subject = subject_of(call);
    if detail.is_empty() {
        format!("{subject}.")
    } else {
        format!("{subject}: {detail}")
    }
}

/// Return the first line of a text, cut at a word if it is too long.
fn first_line(text: &str) -> String {
    let line = text.trim().lines().next().unwrap_or_default().trim();
    if line.chars().count() <= MAX_LINE_LENGTH {
        return line.to_string();
    }
    let start: String = line.chars().take(MAX_LINE_LENGTH).collect();
    let whole_words = start.rsplit_once(' ').map_or(start.as_str(), |(words, _)| words);
    format!("{whole_words} …")
}

/// Return what its recipient does about a call. The person is given the command, an
/// agent the skill that has it.
pub fn next_step(call: &Call) -> String {
    let id = call.task.as_ref().map(ToString::to_string).unwrap_or_default();
    next_step_on(call, &id)
}

/// Return the same with `id` for the task: several calls can share one next step.
pub fn next_step_on(call: &Call, id: &str) -> String {
    match call.recipient {
        Recipient::Person => command_for(call, id),
        Recipient::Planner { .. } | Recipient::Room { .. } => {
            skill_for(call.reason).to_string()
        }
    }
}

fn skill_for(reason: CallReason) -> &'static str {
    match reason {
        CallReason::Asked => "answer it with `cwk-task-answer`",
        CallReason::Stopped => {
            "remove the cause, then let it go on with `cwk-task-lift`"
        }
        CallReason::CheckFailed => {
            "send back the work it was built on, or accept the failure and say why, \
             with `cwk-task-close`"
        }
        CallReason::OutOfDate => "send it back with `cwk-task-close`",
        CallReason::ToAccept => "accept it or send it back, with `cwk-task-close`",
        CallReason::MissingBranch => "name its branch with `cwk-task-create`",
        CallReason::RenamedBranch => {
            "name the new one with `cwk-task-create`. If the work is handed over \
             already, ask the person to rename it back"
        }
        CallReason::UnmergedBranch => {
            "make a task of it on that same branch, for the role that merges, with \
             `cwk-task-create`"
        }
        CallReason::Stranded => {
            "change the plan: what it needs will never be delivered"
        }
        CallReason::PartsFinished => {
            "if work for it is missing, create it with `cwk-task-create`. If not, check \
             the result and hand it over with `cwk-task-handoff`"
        }
        CallReason::Proposed => "decide it with `cwk-proposal-triage`",
        CallReason::ToPlan => {
            "split it with `cwk-task-create`. If it is small, do it yourself and hand it \
             over with `cwk-task-handoff`"
        }
        CallReason::StartFailed
        | CallReason::AgentBlocked
        | CallReason::AgentFaulted
        | CallReason::AgentIdle
        | CallReason::AgentNotBegun
        | CallReason::AgentUnreachable => "tell the person: only they can put it right",
    }
}

fn command_for(call: &Call, id: &str) -> String {
    match call.reason {
        CallReason::Asked => format!("cwk answer --id {id}"),
        CallReason::Stopped => format!("decide, then `cwk task lift --id {id}`"),
        CallReason::StartFailed => match &call.remedy {
            Some(remedy) => refusal::command(remedy),
            None => "fix that; the start is retried every round".to_string(),
        },
        CallReason::AgentBlocked
        | CallReason::AgentFaulted
        | CallReason::AgentIdle
        | CallReason::AgentNotBegun => {
            format!("look at its terminal: cwk room --id {id}")
        }
        CallReason::AgentUnreachable => {
            "fix that where agents run; it is asked again every round".to_string()
        }
        CallReason::CheckFailed => {
            format!(
                "read `cwk task show --id {id}` and send back the work it was built \
                 on, or accept the failure with `cwk task accept --despite`"
            )
        }
        CallReason::OutOfDate => {
            format!("cwk task send-back --id {id} --reason \"...\"")
        }
        CallReason::MissingBranch => format!("cwk task branch --id {id} --to <name>"),
        CallReason::RenamedBranch => format!(
            "`cwk task branch --id {id} --to <new name>`, or rename it back in git"
        ),
        CallReason::UnmergedBranch => {
            "merge it, or make a task of it for the role that merges".to_string()
        }
        CallReason::Stranded => {
            format!("change the plan: `cwk task show --id {id}` shows what is missing")
        }
        CallReason::PartsFinished => {
            format!(
                "if no work for it is missing, check the result, then cwk task hand-off \
                 --id {id} --report \"...\""
            )
        }
        CallReason::ToAccept => format!(
            "cwk task accept --id {id} --report \"...\", or cwk task send-back --id {id} \
             --reason \"...\""
        ),
        CallReason::Proposed => {
            let proposal = call.proposal.as_ref().map(ToString::to_string);
            format!(
                "read `cwk proposal show --id {}`, then `cwk proposal take` or `cwk \
                 proposal reject`",
                proposal.unwrap_or_default()
            )
        }
        CallReason::ToPlan => {
            "agree in the room on what done means: cwk room".to_string()
        }
    }
}
