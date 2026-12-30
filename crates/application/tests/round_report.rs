//! What counts as something that happened in a round, and as a failure.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use std::collections::BTreeMap;

use cwk_application::round::RoundReport;
use cwk_domain::event::Event;
use cwk_domain::failure::Failure;
use cwk_domain::names::TaskId;

#[test]
fn an_agent_that_could_not_be_ended_makes_the_round_a_failure() {
    let still_running = BTreeMap::from([("peb-1".to_string(), Failure::new("stuck"))]);
    let report = RoundReport { still_running, ..RoundReport::default() };
    assert!(report.has_failure() && !report.is_empty());
}

#[test]
fn what_an_agent_was_not_told_and_a_folder_that_stays_are_failures() {
    let because = "deaf".to_string();
    let task = TaskId::new("peb-1").unwrap();
    let untold = Event::AgentNotTold { task, because, remedy: None };
    let because = "locked".to_string();
    let not_removed =
        Event::FolderNotRemoved { folder: "feat-one".to_string(), because };
    let after_news = RoundReport { news: vec![untold], ..RoundReport::default() };
    let after_clearing =
        RoundReport { cleared: vec![not_removed], ..RoundReport::default() };
    assert!(after_news.has_failure() && after_clearing.has_failure());

    let removed = Event::FolderRemoved { folder: "feat-one".to_string() };
    let report = RoundReport { cleared: vec![removed], ..RoundReport::default() };
    assert!(!report.has_failure() && !report.is_empty());
}
