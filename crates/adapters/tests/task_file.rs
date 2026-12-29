//! What a task file may hold, and how a damaged one is refused.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use cwk_adapters::task_file;
use cwk_domain::stage::Stage;

const HEADER: &str = r#""id": "peb-0001", "role": "esp32-app", "title": "Open",
    "stage": "new", "priority": "normal""#;

fn file(fields: &str) -> String {
    format!("---\n{{{HEADER}{fields}}}\n---\n\nTurn the key.\n")
}

fn refusal(text: &str) -> String {
    task_file::read(text).unwrap_err().to_string()
}

#[test]
fn the_text_beneath_the_header_is_the_brief() {
    let task = task_file::read(&file("")).unwrap();
    assert_eq!((task.stage, task.brief.as_str()), (Stage::New, "Turn the key."));
}

#[test]
fn a_stage_nobody_knows_is_refused_by_name() {
    let text = file("").replace("new", "later");
    assert_eq!(refusal(&text), "'later' is not a known stage");
}

#[test]
fn a_header_that_does_not_end_is_refused() {
    assert_eq!(refusal("---\n{}"), "the header fence is never closed");
}

#[test]
fn a_count_that_is_not_a_number_is_not_taken_for_zero() {
    let text = file(r#", "sent-back": "two""#);
    assert!(refusal(&text).contains("`sent-back` has to be a whole number"));
}

#[test]
fn every_field_is_written_back_as_it_was_read() {
    let text = include_str!("files/task-with-every-field.md");
    assert_eq!(task_file::write(&task_file::read(text).unwrap()), text);
}
