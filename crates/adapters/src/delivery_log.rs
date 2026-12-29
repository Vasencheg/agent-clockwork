//! What the last rounds of the motor left behind: which calls were told, and which
//! tasks could not be started.
//!
//! The motor and single commands are different programs, so this is kept in files.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::Path;

use cwk_domain::failure::{Failure, Result};
use cwk_domain::names::TaskId;
use cwk_domain::told_calls::ToldCalls;
use serde::Serialize;
use serde_json::ser::{PrettyFormatter, Serializer};
use serde_json::{Map, Value};

use crate::motor::{self, FOLDER};
use crate::recorded_failure;
use crate::store::{file_failure, make_folder, write_in_folder};

const TOLD_FILE: &str = "told.json";
const REFUSED_FILE: &str = "refused.json";

/// Return which calls were told, and to whom.
pub fn told_calls(root: &Path) -> ToldCalls {
    let text = fs::read_to_string(root.join(FOLDER).join(TOLD_FILE));
    let records = text.ok().and_then(|text| serde_json::from_str(&text).ok());
    ToldCalls(records.unwrap_or_default())
}

/// Add records of calls that were told, and drop those that `is_over` says yes to: if
/// such a call comes again, it is told again.
pub fn update_told_calls(
    root: &Path,
    added: &[String],
    is_over: impl Fn(&str) -> bool,
) -> Result<()> {
    if added.is_empty() && !told_calls(root).0.iter().any(|record| is_over(record)) {
        return Ok(());
    }
    let _lock = lock_file(root, "told.json.lock")?;
    let ToldCalls(mut records) = told_calls(root);
    records.retain(|record| !is_over(record));
    records.extend(added.iter().cloned());
    write_in_folder(&root.join(FOLDER).join(TOLD_FILE), &as_json(&records)?)
}

/// Return why tasks could not be started in the last round, or their agents not told.
/// While no motor runs that is out of date, and nothing is returned.
pub fn failed_starts(root: &Path) -> BTreeMap<TaskId, Failure> {
    if motor::running(root).is_none() {
        return BTreeMap::new();
    }
    let text = fs::read_to_string(root.join(FOLDER).join(REFUSED_FILE));
    let entries: Option<Map<String, Value>> =
        text.ok().and_then(|text| serde_json::from_str(&text).ok());
    let entries = entries.unwrap_or_default();
    let read = |(id, entry): (&String, &Value)| {
        Some((TaskId::new(id).ok()?, recorded_failure::read(entry)?))
    };
    entries.iter().filter_map(read).collect()
}

/// Write down which tasks could not be started in this round.
pub fn save_failed_starts(
    root: &Path,
    failures: &BTreeMap<TaskId, Failure>,
) -> Result<()> {
    if *failures == failed_starts(root) {
        return Ok(());
    }
    let mut entries = Map::new();
    for (id, failure) in failures {
        entries.insert(id.to_string(), recorded_failure::as_entry(failure));
    }
    write_in_folder(&root.join(FOLDER).join(REFUSED_FILE), &as_json(&entries)?)
}

/// Return a lock for the time in which agents are told what is new for them. Without it
/// two programs would tell an agent the same.
pub fn lock_deliveries(root: &Path) -> Result<File> {
    lock_file(root, "saying.lock")
}

fn lock_file(root: &Path, name: &str) -> Result<File> {
    let folder = root.join(FOLDER);
    make_folder(&folder)?;
    let path = folder.join(name);
    let locked = File::create(&path).and_then(|file| file.lock().map(|()| file));
    locked.map_err(|error| file_failure(&path, &error))
}

/// Return a value as text with one entry in a line.
fn as_json(value: &impl Serialize) -> Result<String> {
    let mut text = Vec::new();
    let format = PrettyFormatter::with_indent(b" ");
    value
        .serialize(&mut Serializer::with_formatter(&mut text, format))
        .map_err(|error| Failure::new(format!("a file of the motor: {error}")))?;
    Ok(String::from_utf8_lossy(&text).into_owned())
}
