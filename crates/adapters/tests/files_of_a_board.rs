//! What is written to the files of a board, and what of it is kept.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use std::path::PathBuf;
use std::{env, fs, process};

use cwk_adapters::reserved_resources::{self, Reservations};
use cwk_adapters::{evidence, knowledge, settings_record};
use cwk_domain::names::{
    BranchName, ResourceId, RoleName, TaskId, TaskPrefix, TopicName,
};
use cwk_domain::note::Note;

/// An empty board, which is removed at the end of its test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let folder =
            env::temp_dir().join(format!("cwk-files-{name}-{}", process::id()));
        fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }

    fn settings(&self) -> String {
        fs::read_to_string(self.0.join("settings.toml")).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // What cannot be removed is left to the system, which clears its own folder.
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn role() -> RoleName {
    RoleName::new("dev").unwrap()
}

#[test]
fn a_setting_is_added_and_the_rest_of_the_file_stays() {
    let board = Folder::new("settings");
    let text =
        "# mine\n[git]\n# here too\n[tasks]\n[worktree]\nmax_folders = 2 # few\n";
    fs::write(board.0.join("settings.toml"), text).unwrap();
    settings_record::record_base(&board.0, &BranchName::new("dev").unwrap()).unwrap();
    settings_record::record_prefix(&board.0, &TaskPrefix::new("doo").unwrap()).unwrap();
    let written = board.settings();
    for word in ["# mine\n", "# here too\n", "max_folders = 2 # few\n"] {
        assert!(written.contains(word), "{written}");
    }
    assert!(settings_record::has_base(&board.0).unwrap());
    assert!(settings_record::has_prefix(&board.0).unwrap());
}

#[test]
fn another_text_under_a_taken_name_gets_a_number() {
    let board = Folder::new("evidence");
    let task = TaskId::new("doo-1").unwrap();
    let save = |text: &str| {
        evidence::save(&board.0, &task, &role(), "a log.txt", text.as_bytes())
    };
    assert_eq!(save("one").unwrap(), "a_log.txt");
    assert_eq!(save("one").unwrap(), "a_log.txt");
    let second = save("two").unwrap();
    assert_ne!(second, "a_log.txt");
    let folder = board.0.join("tasks/doo-1/dev");
    assert_eq!(fs::read_to_string(folder.join("a_log.txt")).unwrap(), "one");
    assert_eq!(fs::read_to_string(folder.join(second)).unwrap(), "two");
}

#[test]
fn evidence_that_is_no_text_is_kept_byte_for_byte() {
    let board = Folder::new("capture");
    let task = TaskId::new("doo-1").unwrap();
    let capture = [0xff, 0xfe, 0x00, b'\n', 0x80];
    let name =
        evidence::save(&board.0, &task, &role(), "capture.bin", &capture).unwrap();
    let content = fs::read(board.0.join("tasks/doo-1/dev").join(name)).unwrap();
    assert_eq!(content, capture);
}

#[test]
fn evidence_stays_in_the_folder_of_its_task() {
    let board = Folder::new("escape");
    let task = TaskId::new("doo-1").unwrap();
    let name = evidence::save(&board.0, &task, &role(), "../../up", b"x").unwrap();
    assert!(!name.contains('/'), "{name}");
    assert!(board.0.join("tasks/doo-1/dev").join(name).is_file());
}

#[test]
fn a_note_written_twice_is_corrected() {
    let board = Folder::new("notes");
    let topic = TopicName::new("spi").unwrap();
    let write = |text| {
        let note = Note::new(role(), topic.clone(), text).unwrap();
        knowledge::write(&board.0, &note).unwrap()
    };
    assert!(!write("Slow."));
    assert!(write("Fast."));
    let note = knowledge::read(&board.0, &role(), &topic).unwrap().unwrap();
    assert_eq!(note.text.trim(), "Fast.");
}

#[test]
fn what_the_person_holds_is_read_as_it_was_written() {
    let board = Folder::new("held");
    let bench = ResourceId::new("bench").unwrap();
    let held = Reservations::from([(bench, "a \"test\"".to_string())]);
    reserved_resources::write(&board.0, &held).unwrap();
    assert_eq!(reserved_resources::read(&board.0).unwrap(), held);
}

#[test]
fn a_damaged_list_of_what_is_held_stops_a_start() {
    let board = Folder::new("damaged");
    fs::write(board.0.join("held.json"), "[").unwrap();
    let refusal = reserved_resources::read(&board.0).unwrap_err().to_string();
    assert!(refusal.contains("held.json cannot be read, so nothing starts"));
}
