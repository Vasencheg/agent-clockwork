//! How a change is saved: whole, or not at all.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use std::path::{Path, PathBuf};
use std::{env, fs, process};

use cwk_adapters::store::{Store, write_in_folder, write_text};
use cwk_domain::change::Change;
use cwk_domain::names::{RoleName, TaskId};
use cwk_domain::task::Task;

/// An empty board that is removed at the end of its test.
struct TemporaryBoard(PathBuf);

impl TemporaryBoard {
    fn new(name: &str) -> TemporaryBoard {
        let folder = env::temp_dir().join(format!("cwk-{name}-{}", process::id()));
        fs::create_dir_all(folder.join("tasks")).unwrap();
        TemporaryBoard(folder)
    }

    fn root(&self) -> &Path {
        &self.0
    }

    fn file(&self, id: &str) -> PathBuf {
        self.0.join(format!("tasks/{id}.md"))
    }
}

impl Drop for TemporaryBoard {
    fn drop(&mut self) {
        // What cannot be removed is left to the system, which clears its own folder.
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn task(id: &str) -> Task {
    Task::new(TaskId::new(id).unwrap(), RoleName::new("dev").unwrap(), "Open")
}

fn change_of(ids: &[&str]) -> Change {
    Change { tasks: ids.iter().map(|id| task(id)).collect(), ..Change::default() }
}

#[test]
fn a_saved_task_is_read_again() {
    let board = TemporaryBoard::new("saved");
    Store::read(board.root()).unwrap().save(&change_of(&["peb-1"])).unwrap();
    let reread = Store::read(board.root()).unwrap();
    assert_eq!(reread.board.find(&task("peb-1").id).unwrap().title, "Open");
}

#[test]
fn nothing_is_written_when_one_file_changed_meanwhile() {
    let board = TemporaryBoard::new("stale");
    Store::read(board.root()).unwrap().save(&change_of(&["peb-1"])).unwrap();
    let store = Store::read(board.root()).unwrap();
    fs::write(board.file("peb-1"), "changed by somebody else").unwrap();

    let refusal = store.save(&change_of(&["peb-0", "peb-1"])).unwrap_err();

    assert_eq!(refusal.to_string(), "peb-1 changed on disk since it was read.");
    assert!(!board.file("peb-0").exists());
}

#[test]
fn a_change_that_cannot_be_written_whole_is_taken_back() {
    let board = TemporaryBoard::new("half");
    Store::read(board.root()).unwrap().save(&change_of(&["peb-1", "peb-3"])).unwrap();
    let before = fs::read_to_string(board.file("peb-1")).unwrap();
    // Where the new text of the third file is put before it takes its place.
    let unfinished = format!("tasks/peb-3.md.{}.writing", process::id());
    fs::create_dir(board.root().join(unfinished)).unwrap();

    let mut change = change_of(&["peb-1", "peb-2", "peb-3"]);
    for task in &mut change.tasks {
        task.title = "Closed".to_string();
    }
    assert!(Store::read(board.root()).unwrap().save(&change).is_err());
    assert_eq!(fs::read_to_string(board.file("peb-1")).unwrap(), before);
    assert!(!board.file("peb-2").exists());
}

#[test]
fn a_file_that_somebody_made_meanwhile_is_not_overwritten() {
    let board = TemporaryBoard::new("made");
    let store = Store::read(board.root()).unwrap();
    fs::write(board.file("peb-1"), "made by somebody else").unwrap();
    assert!(store.save(&change_of(&["peb-1"])).is_err());
    let text = fs::read_to_string(board.file("peb-1")).unwrap();
    assert_eq!(text, "made by somebody else");
}

#[test]
fn a_board_that_was_removed_stays_removed() {
    let board = TemporaryBoard::new("removed");
    let gone = board.root().join("gone/.agent-clockwork");
    // The project is still there.
    fs::create_dir(board.root().join("gone")).unwrap();
    assert!(write_in_folder(&gone.join("motor/refused.json"), "{}").is_err());
    assert!(write_text(&gone.join("room.json"), "{}").is_err());
    assert!(!gone.exists());
    // A folder of a board that is there is made.
    let path = board.root().join("motor/refused.json");
    write_in_folder(&path, "{}").unwrap();
    write_in_folder(&path, "{}").unwrap();
}
