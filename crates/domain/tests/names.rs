//! Which names are taken as they are, and which are made from others.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use cwk_domain::names::{ResourceId, TaskPrefix, TopicName};

#[test]
fn a_project_of_several_words_is_named_by_their_first_letters() {
    let prefix = |folder| TaskPrefix::for_project(folder).to_string();
    assert_eq!(prefix("Front-Door_lock"), "fdl");
    assert_eq!(prefix("door"), "doo");
}

#[test]
fn a_folder_that_names_no_prefix_gets_the_usual_one() {
    let usual = TaskPrefix::default();
    assert_eq!(TaskPrefix::for_project("9"), usual);
    assert_eq!(TaskPrefix::for_project("дверь"), usual);
}

#[test]
fn a_prefix_of_other_names_is_refused() {
    let refusal = TaskPrefix::new("prop").unwrap_err().to_string();
    assert_eq!(refusal, "`prop-` begins other names already.");
}

#[test]
fn a_topic_is_the_same_in_capitals() {
    assert_eq!(TopicName::new("SPI-Bus").unwrap(), TopicName::new("spi-bus").unwrap());
}

#[test]
fn a_name_with_a_sign_that_is_not_seen_is_refused() {
    for hidden in ["be\u{200b}nch", "be\u{a0}nch", "be\u{2028}nch", "be\u{1b}[31mnch"] {
        let refusal = ResourceId::new(hidden).unwrap_err().to_string();
        assert!(!refusal.contains(hidden), "{refusal:?}");
    }
    for seen in ["front bench", "дверь", "cafe\u{301}", "ann's \"best\""] {
        assert!(ResourceId::new(seen).is_ok(), "{seen}");
    }
}
