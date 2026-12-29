//! The notes of each role, as files `knowledge/<role>/<topic>.md`.
//!
//! The name of a file is the topic of the note. A file whose name is no topic is
//! reported and not read.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use cwk_domain::failure::{Result, fail};
use cwk_domain::names::{RoleName, TopicName};
use cwk_domain::note::Note;

use crate::store::{
    entries_of, file_failure, files_in, lock_alone, name_of, read_text, write_text,
};

const FOLDER: &str = "knowledge";

/// What a role has written down.
#[derive(Debug, Clone, Default)]
pub struct Topics {
    pub topics: Vec<TopicName>,
    /// The names of files that cannot be topics.
    pub misnamed: Vec<String>,
}

/// Return what a role has notes about.
pub fn topics_of(root: &Path, role: &RoleName) -> Result<Topics> {
    let mut topics = Topics::default();
    for path in files_in(&folder_of(root, role)?)? {
        let name = name_of(&path);
        match TopicName::new(&name) {
            // A topic is written in small letters, so a file with others is never found.
            Ok(topic) if topic.to_string() == name => topics.topics.push(topic),
            _ => topics.misnamed.push(name),
        }
    }
    topics.topics.sort();
    Ok(topics)
}

/// Return the topics of every role that has notes.
pub fn all_topics(root: &Path) -> Result<BTreeMap<RoleName, Vec<TopicName>>> {
    let mut all = BTreeMap::new();
    for path in entries_of(&root.join(FOLDER))? {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if !path.is_dir() || !is_plain_name(&name) {
            continue;
        }
        let role = RoleName::new(&name)?;
        let topics = topics_of(root, &role)?.topics;
        if !topics.is_empty() {
            all.insert(role, topics);
        }
    }
    Ok(all)
}

/// Return how many notes there are.
pub fn count_notes(root: &Path) -> Result<usize> {
    Ok(all_topics(root)?.values().map(Vec::len).sum())
}

/// Return the note of a role about a topic, if there is one.
pub fn read(root: &Path, role: &RoleName, topic: &TopicName) -> Result<Option<Note>> {
    let path = path_of(root, role, topic)?;
    if !path.is_file() {
        return Ok(None);
    }
    let text = read_text(&path)?;
    Ok(Some(Note { role: role.clone(), topic: topic.clone(), text }))
}

/// Write a note, and return whether it took the place of another one.
pub fn write(root: &Path, note: &Note) -> Result<bool> {
    let folder = folder_of(root, &note.role)?;
    fs::create_dir_all(&folder).map_err(|error| file_failure(&folder, &error))?;
    let _lock = lock_alone(&folder)?;
    let path = path_of(root, &note.role, &note.topic)?;
    let is_corrected = path.is_file();
    write_text(&path, &note.text)?;
    Ok(is_corrected)
}

fn path_of(root: &Path, role: &RoleName, topic: &TopicName) -> Result<PathBuf> {
    Ok(folder_of(root, role)?.join(format!("{topic}.md")))
}

fn folder_of(root: &Path, role: &RoleName) -> Result<PathBuf> {
    let name = role.to_string();
    if !is_plain_name(&name) {
        return fail(format!(
            "{role} cannot be used as a directory name: it contains a separator or a \
             dot."
        ));
    }
    Ok(root.join(FOLDER).join(name))
}

/// Return whether a name has only letters, digits, `-` and `_`.
fn is_plain_name(name: &str) -> bool {
    let is_plain =
        |letter: char| letter.is_ascii_alphanumeric() || "-_".contains(letter);
    !name.is_empty() && name.chars().all(is_plain)
}
