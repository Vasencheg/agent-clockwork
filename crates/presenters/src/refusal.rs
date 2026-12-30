//! A refusal in words: what is so, then what to do about it.
//!
//! A person is given the command. An agent is given the skill that has the command, or
//! is told that only the person can do it.

use cwk_domain::failure::{Failure, Remedy};

/// Said to an agent after a line that is not one of its commands. The list of the
/// commands does not say when each is used, and an agent that is sent there does not
/// open the skill.
pub const WHERE_COMMANDS_ARE: &str =
    "Your commands are in the skills: open the one for what you want to do.";

/// Return the refusal with the command to type.
pub fn for_person(failure: &Failure) -> String {
    match &failure.remedy {
        None => failure.because.clone(),
        Some(remedy) => format!("{} {}", failure.because, command(remedy)),
    }
}

/// Return the refusal with the skill to use.
pub fn for_agent(failure: &Failure) -> String {
    match &failure.remedy {
        None => failure.because.clone(),
        Some(remedy) => format!("{} {}", failure.because, skill(remedy)),
    }
}

fn skill(remedy: &Remedy) -> &'static str {
    match remedy {
        Remedy::LiftTask(_) => "Let it go on with `cwk-task-lift`.",
        Remedy::ListTasks | Remedy::ListProposals => "Check the ID.",
        Remedy::ShowTask(_) => "See why with `cwk-board-status`.",
        Remedy::DecideProposals => "Decide each with `cwk-proposal-triage`.",
        Remedy::RunAgain => "Run the command again.",
        Remedy::ReadAgain(_) => "Read it again.",
        Remedy::NameBranch(_) => "Name one with `cwk-task-create`.",
        Remedy::NameNewBranch => "Name one as `cwk-task-create` says.",
        Remedy::NameRole => "Say which role you work in.",
        Remedy::NameProvenance => "Say it as `cwk-task-handoff` tells you.",
        Remedy::GiveReason => "To accept it all the same, see `cwk-task-close`.",
        Remedy::WaitForLift(_) => {
            "Commit the files you changed with `cwk-task-checkpoint` and name them, \
             then end your turn. You are told when the task goes on."
        }
        Remedy::DeclareResource(_) => {
            "Declare it with `cwk-resource-declare`, or drop the requirement."
        }
        Remedy::ListResources => "See what is declared with `cwk-resource-declare`.",
        Remedy::ListNotes => "See the notes with `cwk-knowledge-load`.",
        Remedy::AskToMerge(_) => "Ask for the merge with `cwk-task-ask`.",
        Remedy::ReleaseResource(_)
        | Remedy::OpenRoom
        | Remedy::ChooseRoles
        | Remedy::ReplaceRoles
        | Remedy::RecordBaseBranch
        | Remedy::SetUpBoard
        | Remedy::ChooseRoomRole
        | Remedy::ShowMotor => "Only the person can do that.",
    }
}

/// Return the command for a person to type.
pub fn command(remedy: &Remedy) -> String {
    match remedy {
        Remedy::LiftTask(task) | Remedy::WaitForLift(task) => {
            format!("To let it go on: `cwk task lift --id {task}`.")
        }
        Remedy::SetUpBoard => "To set it up again: `cwk init`.".to_string(),
        Remedy::RecordBaseBranch => {
            "Switch to that branch and run `cwk init`: it changes nothing else."
                .to_string()
        }
        Remedy::OpenRoom => "To open it: `cwk room`.".to_string(),
        Remedy::ChooseRoomRole => {
            "To choose the role: `cwk room --role <role>`.".to_string()
        }
        Remedy::ShowMotor => "To see since when: `cwk motor status`.".to_string(),
        Remedy::ReadAgain(task) => {
            format!("To look again and decide: `cwk answer --id {task}`.")
        }
        Remedy::ShowTask(task) => {
            format!("To see why: `cwk task show --id {task}`.")
        }
        Remedy::DecideProposals => {
            "To decide each: `cwk proposal take` or `cwk proposal reject`.".to_string()
        }
        Remedy::ChooseRoles => {
            "Name a folder with `--folder <folder>`, or a role with `--id <role>`."
                .to_string()
        }
        Remedy::ReplaceRoles => {
            "To take the new one in its place, add `--replace`.".to_string()
        }
        Remedy::RunAgain => "Run the command again.".to_string(),
        Remedy::ListTasks => "To see the tasks: `cwk board`.".to_string(),
        Remedy::NameBranch(task) => {
            format!("To name one: `cwk task branch --id {task} --to <name>`.")
        }
        Remedy::NameNewBranch => "Add `--branch <name>`.".to_string(),
        Remedy::NameRole => "Add `--role <role>`.".to_string(),
        Remedy::NameProvenance => {
            "Add `--how code`, `--how hand` or `--how outside`, and `--source <where>`."
                .to_string()
        }
        Remedy::GiveReason => {
            "To accept it all the same, add `--despite \"<why>\"`.".to_string()
        }
        Remedy::ListProposals => {
            "To see the proposals: `cwk proposal list`.".to_string()
        }
        Remedy::DeclareResource(resource) => {
            format!("To declare it: `cwk resource declare --id {resource}`.")
        }
        Remedy::ListResources => {
            "To see what is declared: `cwk resource list`.".to_string()
        }
        Remedy::ReleaseResource(resource) => {
            format!("To free it: `cwk resource release --id {resource}`.")
        }
        Remedy::AskToMerge(task) => {
            format!("To agree when it asks: `cwk answer --id {task}`.")
        }
        Remedy::ListNotes => "To see the notes: `cwk knowledge list`.".to_string(),
    }
}
