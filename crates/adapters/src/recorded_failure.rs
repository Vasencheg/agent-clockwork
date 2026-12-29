//! A failure as an entry of a JSON file, for another program of the engine to read.
//!
//! What can be done about it is kept as a value and not in words, because the reader may
//! be a person or an agent, and they are told different things.

use cwk_domain::failure::{Failure, Remedy};
use cwk_domain::names::{ResourceId, TaskId};
use serde_json::{Value, json};

/// Return the entry for a failure.
pub fn as_entry(failure: &Failure) -> Value {
    let (act, subject) = failure.remedy.as_ref().map(recorded_remedy).unzip();
    json!({"because": failure.because, "act": act, "subject": subject})
}

/// Return the failure of an entry, or `None` if another version of the engine wrote it.
pub fn read(entry: &Value) -> Option<Failure> {
    let because = entry["because"].as_str()?.to_string();
    let Some(act) = entry["act"].as_str() else {
        return Some(Failure { because, remedy: None });
    };
    let subject = entry["subject"].as_str().unwrap_or_default();
    let recorded = (act, subject.to_string());
    let mut remedies = remedies_about(subject).into_iter();
    let remedy = remedies.find(|remedy| recorded_remedy(remedy) == recorded)?;
    Some(Failure { because, remedy: Some(remedy) })
}

/// Return every remedy there is, done to what `subject` names.
fn remedies_about(subject: &str) -> Vec<Remedy> {
    let mut remedies = vec![
        Remedy::ListTasks,
        Remedy::OpenRoom,
        Remedy::ChooseRoomRole,
        Remedy::ListProposals,
        Remedy::DecideProposals,
        Remedy::ListResources,
        Remedy::ListNotes,
        Remedy::ShowMotor,
        Remedy::RecordBaseBranch,
        Remedy::SetUpBoard,
        Remedy::ChooseRoles,
        Remedy::ReplaceRoles,
        Remedy::RunAgain,
        Remedy::NameNewBranch,
        Remedy::NameRole,
        Remedy::NameProvenance,
        Remedy::GiveReason,
    ];
    if let Ok(task) = TaskId::new(subject) {
        remedies.extend([
            Remedy::ShowTask(task.clone()),
            Remedy::LiftTask(task.clone()),
            Remedy::TellAgent(task.clone()),
            Remedy::ReadAgain(task.clone()),
            Remedy::NameBranch(task.clone()),
            Remedy::WaitForLift(task.clone()),
            Remedy::AskToMerge(task),
        ]);
    }
    if let Ok(resource) = ResourceId::new(subject) {
        remedies.extend([
            Remedy::DeclareResource(resource.clone()),
            Remedy::ReleaseResource(resource),
        ]);
    }
    remedies
}

/// Return the word for a remedy and the name of what it is done to.
fn recorded_remedy(remedy: &Remedy) -> (&'static str, String) {
    let (act, subject) = match remedy {
        Remedy::ListTasks => ("list-tasks", None),
        Remedy::ShowTask(task) => ("show-task", Some(task.to_string())),
        Remedy::LiftTask(task) => ("lift-task", Some(task.to_string())),
        Remedy::TellAgent(task) => ("tell-agent", Some(task.to_string())),
        Remedy::OpenRoom => ("open-room", None),
        Remedy::ChooseRoomRole => ("choose-room-role", None),
        Remedy::ReadAgain(task) => ("read-again", Some(task.to_string())),
        Remedy::NameBranch(task) => ("name-branch", Some(task.to_string())),
        Remedy::ListProposals => ("list-proposals", None),
        Remedy::DecideProposals => ("decide-proposals", None),
        Remedy::DeclareResource(name) => ("declare-resource", Some(name.to_string())),
        Remedy::ListResources => ("list-resources", None),
        Remedy::ReleaseResource(name) => ("release-resource", Some(name.to_string())),
        Remedy::ListNotes => ("list-notes", None),
        Remedy::AskToMerge(task) => ("ask-to-merge", Some(task.to_string())),
        Remedy::ShowMotor => ("show-motor", None),
        Remedy::RecordBaseBranch => ("record-base-branch", None),
        Remedy::SetUpBoard => ("set-up-board", None),
        Remedy::ChooseRoles => ("choose-roles", None),
        Remedy::ReplaceRoles => ("replace-roles", None),
        Remedy::RunAgain => ("run-again", None),
        Remedy::NameNewBranch => ("name-new-branch", None),
        Remedy::NameRole => ("name-role", None),
        Remedy::NameProvenance => ("name-provenance", None),
        Remedy::GiveReason => ("give-reason", None),
        Remedy::WaitForLift(task) => ("wait-for-lift", Some(task.to_string())),
    };
    (act, subject.unwrap_or_default())
}
