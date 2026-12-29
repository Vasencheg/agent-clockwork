//! What the journal says that an agent has not heard yet.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use std::{env, fs, process};

use cwk_adapters::journal::{self, Journal, News};
use cwk_domain::event::Event;
use cwk_domain::names::TaskId;
use cwk_domain::stage::Stage;

#[test]
fn only_work_that_is_open_again_was_sent_back() {
    let folder = env::temp_dir().join(format!("cwk-journal-{}", process::id()));
    fs::create_dir_all(&folder).unwrap();
    // A goal is in progress again, and other work is new.
    let moves = [
        ("peb-1", Stage::New),
        ("peb-2", Stage::InProgress),
        ("peb-3", Stage::Closed),
        ("peb-4", Stage::Abandoned),
    ];
    let events = moves.map(|(id, after)| Event::TaskMoved {
        task: TaskId::new(id).unwrap(),
        before: Stage::Fixed,
        after,
        report: String::new(),
    });
    journal::append(&folder, &events, None).unwrap();
    let journal = Journal::read(&folder).unwrap();
    fs::remove_dir_all(&folder).unwrap();
    let was_returned = moves.map(|(id, _)| {
        let news = journal.untold_news(&TaskId::new(id).unwrap(), None);
        matches!(news[..], [News::Returned])
    });
    assert_eq!(was_returned, [true, true, false, false]);
}
