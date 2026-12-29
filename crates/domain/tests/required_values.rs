//! Values that say something only with a text are refused without one.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use cwk_domain::contract::{Delivery, Provenance};
use cwk_domain::names::{ProposalId, RoleName};
use cwk_domain::proposal::{Proposal, Resolution};
use cwk_domain::question::{Answer, Audience, Question};
use cwk_domain::task::{Halt, HaltKind, Step};

#[test]
fn a_halt_has_a_reason() {
    let halt = |reason: &str| {
        Halt { kind: HaltKind::Escalation, reason: reason.to_string() }.checked()
    };
    assert!(halt("no board").is_ok());
    assert!(halt("").is_err());
}

#[test]
fn a_step_has_a_message_and_a_commit() {
    let step = |message: &str, commit: &str| {
        Step { message: message.to_string(), commit: commit.to_string() }.checked()
    };
    assert!(step("Write it", "a1").is_ok());
    assert!(step("", "a1").is_err());
    assert!(step("Write it", "").is_err());
}

#[test]
fn a_delivery_has_a_value_and_its_source() {
    let delivery = |value: &str, source: &str, commit: &str| {
        let provenance =
            Provenance::Code { source: source.to_string(), commit: commit.to_string() };
        Delivery { value: value.to_string(), provenance }.checked()
    };
    assert!(delivery("3", "count.py", "a1").is_ok());
    assert!(delivery("", "count.py", "a1").is_err());
    assert!(delivery("3", "", "a1").is_err());
    assert!(delivery("3", "count.py", "").is_err());
}

#[test]
fn a_question_and_its_answer_have_a_text() {
    let question = |text: &str, answer: Option<&str>| {
        let answer = answer.map(|text| Answer {
            text: text.to_string(),
            author: None,
            is_agreed: false,
        });
        let text = text.to_string();
        Question { text, audience: Audience::Person, merge: None, answer }.checked()
    };
    assert!(question("Which?", None).is_ok());
    assert!(question("", None).is_err());
    assert!(question("Which?", Some("")).is_err());
}

#[test]
fn a_proposal_is_not_rejected_without_a_reason() {
    let proposal = Proposal {
        id: ProposalId::new("prop-1").unwrap(),
        title: "Bell".to_string(),
        author: RoleName::new("dev").unwrap(),
        why: String::new(),
        task: None,
        resolution: Resolution::Open,
    };
    assert!(proposal.rejected("").is_err());
    assert!(proposal.rejected("Too loud").is_ok());
    assert!(Proposal { title: String::new(), ..proposal }.checked().is_err());
}
