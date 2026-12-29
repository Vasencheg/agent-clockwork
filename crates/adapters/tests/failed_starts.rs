//! Why tasks could not be started is kept in a file between two rounds. What can be
//! done about it has to come back as it was written, whatever it is.
#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use std::collections::BTreeMap;
use std::{env, fs, process};

use cwk_adapters::delivery_log::{failed_starts, save_failed_starts};
use cwk_adapters::motor::MotorLock;
use cwk_domain::failure::{Failure, Remedy};
use cwk_domain::motor::MotorStatus;
use cwk_domain::names::{ResourceId, TaskId};

#[test]
fn every_remedy_comes_back_as_it_was_written() {
    let task = TaskId::new("peb-1").unwrap();
    let bench = ResourceId::new("bench").unwrap();
    let remedies = [
        Remedy::ListTasks,
        Remedy::ShowTask(task.clone()),
        Remedy::LiftTask(task.clone()),
        Remedy::TellAgent(task.clone()),
        Remedy::OpenRoom,
        Remedy::ChooseRoomRole,
        Remedy::ReadAgain(task.clone()),
        Remedy::NameBranch(task.clone()),
        Remedy::WaitForLift(task.clone()),
        Remedy::ListProposals,
        Remedy::DecideProposals,
        Remedy::DeclareResource(bench.clone()),
        Remedy::ListResources,
        Remedy::ReleaseResource(bench),
        Remedy::ListNotes,
        Remedy::AskToMerge(task),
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
    // One that is missing here would be missing where they are read, too.
    let declared = include_str!("../../domain/src/failure.rs");
    let declared = declared.split("pub enum Remedy {").nth(1).unwrap();
    let declared = declared.split("\n}").next().unwrap().lines();
    let count = declared.filter(|line| line.ends_with(',')).count();
    assert_eq!(remedies.len(), count);
    let mut failures = BTreeMap::new();
    for (number, remedy) in remedies.into_iter().enumerate() {
        let id = TaskId::new(&format!("peb-{number}")).unwrap();
        failures.insert(id, Failure::new("It is so.").with(remedy));
    }
    let root = env::temp_dir().join(format!("cwk-failed-starts-{}", process::id()));
    fs::create_dir_all(&root).unwrap();
    // Without a motor the file is out of date, and nothing would be read.
    let lock = MotorLock::take(&root, &MotorStatus::SingleRound).unwrap();
    save_failed_starts(&root, &failures).unwrap();
    let read = failed_starts(&root);
    drop(lock);
    fs::remove_dir_all(&root).unwrap();
    assert_eq!(read, failures);
}
