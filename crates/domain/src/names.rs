//! Names of things on a board. Each has a type of its own, so that the compiler refuses
//! the name of a role where a task is expected.

use std::collections::BTreeSet;
use std::fmt;

use crate::failure::{Result, fail};

/// Refuse a text that is empty or has spaces around it.
fn checked(text: &str, kind: &str) -> Result<String> {
    if text.is_empty() {
        return fail(format!("a {kind} cannot be empty"));
    }
    if text != text.trim() {
        return fail(format!(
            "a {kind} cannot be padded with spaces: '{}'",
            text.escape_debug()
        ));
    }
    Ok(text.to_string())
}

/// Refuse a text that cannot name one file in the folder of its kind.
fn checked_file_name(text: &str, kind: &str) -> Result<String> {
    checked(text, kind)?;
    let is_unsafe = |letter: char| "/\\".contains(letter) || !is_printable(letter);
    if text.starts_with('.') || text.contains(is_unsafe) {
        return fail(format!(
            "a {kind} names a file, so it cannot be '{}'. Leave out slashes and a dot in \
             front.",
            text.escape_debug()
        ));
    }
    Ok(text.to_string())
}

/// Return whether a reader sees the letter. A name with one that is not seen looks like
/// another name.
fn is_printable(letter: char) -> bool {
    // `escape_debug` leaves such letters as they are, apart from quotes. An accent is
    // one if it has a letter in front.
    let shown = format!("a{letter}");
    "\"'".contains(letter) || shown.escape_debug().eq(shown.chars())
}

/// Identifies one task: `doo-1a2b`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TaskId(String);

impl TaskId {
    /// Return the name, or why the text cannot be one.
    pub fn new(text: &str) -> Result<Self> {
        Ok(Self(checked_file_name(text, "task id")?))
    }
}

impl fmt::Display for TaskId {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// Names a role. The engine itself knows no role by name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RoleName(String);

impl RoleName {
    /// Return the name, or why the text cannot be one.
    pub fn new(text: &str) -> Result<Self> {
        Ok(Self(checked_file_name(text, "role name")?))
    }
}

impl fmt::Display for RoleName {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// Names something there is only a few of, such as a bench.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ResourceId(String);

impl ResourceId {
    /// Return the name, or why the text cannot be one.
    pub fn new(text: &str) -> Result<Self> {
        Ok(Self(checked_file_name(text, "resource name")?))
    }
}

impl fmt::Display for ResourceId {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// Identifies one proposal: `prop-1a2b`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProposalId(String);

impl ProposalId {
    /// Return the name, or why the text cannot be one.
    pub fn new(text: &str) -> Result<Self> {
        Ok(Self(checked_file_name(text, "proposal id")?))
    }
}

impl fmt::Display for ProposalId {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// Identifies the room of a board, and its terminal.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RoomId(String);

impl RoomId {
    /// Return the name, or why the text cannot be one.
    pub fn new(text: &str) -> Result<Self> {
        Ok(Self(checked_file_name(text, "room id")?))
    }
}

impl fmt::Display for RoomId {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// Names a git branch.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BranchName(String);

impl BranchName {
    /// Return the name, or why the text cannot be one.
    pub fn new(text: &str) -> Result<Self> {
        Ok(Self(checked(text, "branch name")?))
    }
}

impl fmt::Display for BranchName {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// Names a contract within the task that promises it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContractName(String);

impl ContractName {
    /// Return the name, or why the text cannot be one.
    pub fn new(text: &str) -> Result<Self> {
        Ok(Self(checked(text, "contract name")?))
    }
}

impl fmt::Display for ContractName {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// Names a skill, and the folder it is in.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SkillName(String);

impl SkillName {
    /// Return the name, or why the text cannot be one.
    pub fn new(text: &str) -> Result<Self> {
        Ok(Self(checked_file_name(text, "skill name")?))
    }
}

impl fmt::Display for SkillName {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// Names a document of the engine or of a board, and its file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DocumentName(String);

impl DocumentName {
    /// Return the name, or why the text cannot be one.
    pub fn new(text: &str) -> Result<Self> {
        Ok(Self(checked_file_name(text, "document name")?))
    }
}

impl fmt::Display for DocumentName {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// Names a template of a prompt, and its file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PromptName(String);

impl PromptName {
    /// Return the name, or why the text cannot be one.
    pub fn new(text: &str) -> Result<Self> {
        Ok(Self(checked_file_name(text, "prompt name")?))
    }
}

impl fmt::Display for PromptName {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// Names a model of an agent program. Which there are, only the program knows.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModelName(String);

impl ModelName {
    /// Return the name, or why the text cannot be one.
    pub fn new(text: &str) -> Result<Self> {
        Ok(Self(checked(text, "model name")?))
    }
}

impl fmt::Display for ModelName {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// Names what a note is about, and its file. Capital letters are made small.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TopicName(String);

impl TopicName {
    /// Return the name, or why the text cannot be one.
    pub fn new(text: &str) -> Result<Self> {
        let name = checked(text, "topic name")?.to_lowercase();
        let is_known = |character: &char| {
            character.is_ascii_alphanumeric() || "-_".contains(*character)
        };
        let unknown: BTreeSet<char> =
            name.chars().filter(|character| !is_known(character)).collect();
        if unknown.is_empty() {
            return Ok(Self(name));
        }
        let unknown: Vec<String> =
            unknown.iter().map(|character| format!("'{character}'")).collect();
        fail(format!(
            "the topic '{text}' has {}. It can have letters, digits, hyphens and \
             underscores.",
            unknown.join(", ")
        ))
    }
}

impl fmt::Display for TopicName {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// What the IDs of other things on a board begin with, so those of tasks may not.
const TAKEN_PREFIXES: [&str; 2] = ["prop", "room"];

/// What the IDs of all tasks of a project begin with: `doo` in `doo-1a2b`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskPrefix(String);

impl TaskPrefix {
    /// Return the prefix, or why the text cannot be one.
    pub fn new(text: &str) -> Result<Self> {
        let is_small = |letter: char| letter.is_ascii_lowercase();
        let is_known = |letter: char| is_small(letter) || letter.is_ascii_digit();
        if !(2..=8).contains(&text.len())
            || !text.starts_with(is_small)
            || !text.chars().all(is_known)
        {
            return fail(format!(
                "'{text}' cannot begin the names of tasks. Use 2 to 8 small letters and \
                 digits, a letter first."
            ));
        }
        if TAKEN_PREFIXES.contains(&text) {
            return fail(format!("`{text}-` begins other names already."));
        }
        Ok(Self(text.to_string()))
    }

    /// Return a prefix for the project in a folder of that name.
    ///
    /// Several words give their first letters, and one word gives its first three.
    pub fn for_project(folder: &str) -> TaskPrefix {
        let folder = folder.to_lowercase();
        let words = folder.split(|character: char| !character.is_ascii_alphanumeric());
        let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
        let initials = words.iter().filter_map(|word| word.chars().next());
        let initials: String = initials.take(8).collect();
        let start: String = words.concat().chars().take(3).collect();
        let prefix = TaskPrefix::new(&initials).or_else(|_| TaskPrefix::new(&start));
        prefix.unwrap_or_default()
    }

    /// Return the ID of one task.
    pub fn with_ending(&self, ending: &str) -> TaskId {
        TaskId(format!("{}-{ending}", self.0))
    }
}

impl Default for TaskPrefix {
    /// Return the prefix of a board that does not name one.
    fn default() -> Self {
        Self("peb".to_string())
    }
}

impl fmt::Display for TaskPrefix {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.0)
    }
}
