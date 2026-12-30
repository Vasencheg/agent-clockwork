//! What a command changed: a line for each thing, then what happened because of it. The
//! motor prints the same lines for what it did.

use cwk_domain::change::Change;
use cwk_domain::event::Event;
use cwk_domain::failure::Failure;
use cwk_domain::proposal::Resolution;

use crate::text::Text;
use crate::{refusal, theme};

/// Return the lines about a change.
pub fn as_lines(change: &Change) -> Vec<Text> {
    if let [Event::StepTaken { task, step, .. }] = &change.events[..] {
        let step = format!("{}  {}", step.commit, step.message);
        return vec![theme::changed(&task.to_string(), &step, "")];
    }
    let mut lines = Vec::new();
    for task in &change.tasks {
        let stage = task.stage.as_text();
        lines.push(theme::changed(&task.id.to_string(), stage, &task.title));
    }
    for proposal in &change.proposals {
        let state = match proposal.resolution {
            Resolution::Open => "filed",
            Resolution::Accepted(_) => "taken up",
            Resolution::Rejected(_) => "turned down",
        };
        lines.push(theme::changed(&proposal.id.to_string(), state, &proposal.title));
    }
    for resource in &change.resources {
        let state = format!("{} declared", resource.capacity);
        lines.push(theme::changed(&resource.id.to_string(), &state, ""));
    }
    for event in &change.events {
        let text = event_text(event);
        lines.push(theme::note(&match event {
            // Where several tasks changed, each move says of which it is.
            Event::TaskMoved { task, .. } if change.tasks.len() > 1 => {
                format!("{task} {text}")
            }
            _ => text,
        }));
    }
    lines
}

/// Return what happened for the person, without of which task.
pub fn event_text(event: &Event) -> String {
    describe(event, refusal::for_person)
}

/// Return what happened, without of which task. `words` tells the reader what to do
/// about a failure.
pub fn describe(event: &Event, words: fn(&Failure) -> String) -> String {
    match event {
        Event::TaskMoved { before, after, .. } => {
            format!("stage: {} → {}", before.as_text(), after.as_text())
        }
        Event::ContractDelivered { contract } => format!("delivered: {contract}"),
        Event::BranchNamed { before: None, after, .. } => format!("branch: {after}"),
        Event::BranchNamed { before: Some(before), after, .. } => {
            format!("branch: {before} → {after}")
        }
        Event::StepTaken { .. } => "step taken".to_string(),
        Event::ContractWithdrawn { contract, reason } => {
            format!("withdrawn: {contract}, because {reason}")
        }
        Event::TaskHalted { .. } => "task halted".to_string(),
        Event::TaskLifted { .. } => "task lifted".to_string(),
        Event::QuestionAsked { .. } => "question asked".to_string(),
        Event::QuestionAnswered { .. } => "question answered".to_string(),
        Event::NewFilesTaken { files, .. } => format!(
            "new files taken, because git does not track them: {}",
            files.join(", ")
        ),
        Event::AgentStarted { .. } => "agent started".to_string(),
        Event::AgentLeftRunning { .. } => "agent left running".to_string(),
        Event::RoomEntered { .. } => "room entered".to_string(),
        Event::AgentCarriedOn { .. } => "agent carried on".to_string(),
        Event::AgentNotTold { because, remedy, .. } => {
            let reason = Failure { because: because.clone(), remedy: remedy.clone() };
            format!("agent not told: {}", words(&reason))
        }
        Event::FollowUpFailed { because, remedy } => {
            let reason = Failure { because: because.clone(), remedy: remedy.clone() };
            format!("saved, but not all that follows was done: {}", words(&reason))
        }
        Event::FolderRemoved { folder } => format!("folder removed: {folder}"),
        Event::FolderNotRemoved { because, .. } => {
            format!("folder not removed: {because}")
        }
        Event::BranchDeleted { branch } => {
            format!("branch deleted, because it has no commits of its own: {branch}")
        }
        Event::CallTold { .. } => "somebody told".to_string(),
        Event::MotorStarted { .. } => "motor started".to_string(),
        Event::MotorStopped { .. } => "motor stopped".to_string(),
        Event::TaskEdited { old_brief, added_needs, removed_needs, .. } => {
            let mut parts = Vec::new();
            if old_brief.is_some() {
                parts.push("new description".to_string());
            }
            parts.extend(added_needs.iter().map(|need| format!("now needs {need}")));
            let removed = removed_needs.iter();
            parts.extend(removed.map(|need| format!("no longer needs {need}")));
            format!("edited: {}", parts.join(", "))
        }
        Event::PriorityChanged { before, after, .. } => {
            format!("priority: {} → {}", before.as_text(), after.as_text())
        }
        Event::ProposalFiled { .. } => "proposal filed".to_string(),
        Event::ProposalResolved { .. } => "proposal resolved".to_string(),
        Event::EvidenceKept { name, .. } => format!("attached as {name}"),
        Event::NoteWritten { .. } => "note written".to_string(),
        Event::RoleInstalled { .. } => "role installed".to_string(),
        Event::ResourceDeclared { .. } => "resource declared".to_string(),
        Event::ResourceUndeclared { resource } => {
            format!("{resource} is not declared any more")
        }
    }
}
