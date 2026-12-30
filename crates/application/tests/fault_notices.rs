//! When the person hears of a fault of the motor.

use std::cell::RefCell;
use std::collections::BTreeMap;

use cwk_application::fault_notices::FaultNotices;
use cwk_domain::failure::{Failure, fail};
use cwk_domain::motor::MotorFault;

/// Run a round for each entry, and return what the person was told in each. An entry
/// names the agents that could not be ended, and whether a step failed.
fn notices_in(rounds: &[(&[&str], bool)]) -> Vec<Vec<String>> {
    let mut notices = FaultNotices::default();
    let after = |(agents, is_failed): &(&[&str], bool)| {
        let as_failure = |agent: &&str| (agent.to_string(), Failure::new(*agent));
        let still_running: BTreeMap<String, Failure> =
            agents.iter().map(as_failure).collect();
        let fault = is_failed.then(|| (MotorFault::FailedStep, Failure::new("step")));
        let sent = RefCell::new(Vec::new());
        let unsent = notices.after_round(fault, Some(&still_running), |_, failure| {
            sent.borrow_mut().push(failure.because.clone());
            Ok(())
        });
        assert_eq!(unsent, []);
        sent.into_inner()
    };
    rounds.iter().map(after).collect()
}

#[test]
fn an_agent_that_cannot_be_ended_is_told_once() {
    let still_running: (&[&str], bool) = (&["peb-1"], false);
    let expected = [vec![], vec!["peb-1"], vec![], vec![], vec![], vec!["peb-1"]];
    // It is ended in the fourth round, and another one is left later.
    let sent = notices_in(&[
        still_running,
        still_running,
        still_running,
        (&[], false),
        still_running,
        still_running,
    ]);
    assert_eq!(sent, expected);
}

#[test]
fn a_lasting_fault_does_not_hide_an_agent() {
    let sent =
        notices_in(&[(&[], true), (&[], true), (&["peb-1"], true), (&["peb-1"], true)]);
    assert_eq!(sent, [vec![], vec!["step"], vec![], vec!["peb-1"]]);
}

#[test]
fn a_notice_that_was_not_sent_is_sent_later() {
    let mut notices = FaultNotices::default();
    let still_running = BTreeMap::from([("peb-1".to_string(), Failure::new("left"))]);
    let mut unsent_after = |is_heard: bool| {
        let send = |_, _: &Failure| if is_heard { Ok(()) } else { fail("no desktop") };
        notices.after_round(None, Some(&still_running), send).len()
    };
    let unsent = [false, false, false, true, false].map(&mut unsent_after);
    assert_eq!(unsent, [0, 1, 1, 0, 0]);
}

#[test]
fn it_is_told_when_nothing_starts_after_a_smaller_fault() {
    let mut notices = FaultNotices::default();
    let sent = RefCell::new(Vec::new());
    let (part, whole) = (MotorFault::FailedStep, MotorFault::NoRound);
    for fault in [part, part, whole, whole, part, whole] {
        let send = |fault, _: &Failure| {
            sent.borrow_mut().push(fault);
            Ok(())
        };
        notices.after_round(Some((fault, Failure::new("x"))), None, send);
    }
    assert_eq!(sent.into_inner(), [part, whole]);
}

#[test]
fn a_round_that_did_not_look_says_nothing_about_agents() {
    let mut notices = FaultNotices::default();
    let still_running = BTreeMap::from([("peb-1".to_string(), Failure::new("left"))]);
    let sent = RefCell::new(0);
    let looked = Some(&still_running);
    let told_after = [looked, None, looked, None, looked].map(|still_running| {
        notices.after_round(None, still_running, |_, _| {
            *sent.borrow_mut() += 1;
            Ok(())
        });
        *sent.borrow()
    });
    assert_eq!(told_after, [0, 0, 1, 1, 1]);
}
