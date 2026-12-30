//! Let the person write a longer text in their own editor, as `git commit` does.
//!
//! The text stays in a file until it is recorded, so it is not lost if the command
//! fails.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{self, Command, ExitStatus};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, io};

use cwk_domain::failure::{Failure, Result, fail};

/// What is under this line is there to be read, and is not part of the text.
const BORDER: &str = "------ write above this line; what is below is not sent ------";

/// Tried in this order when the person has not named an editor.
const USUAL_EDITORS: [&str; 3] = ["nano", "vim", "vi"];

/// A written text, and the file that keeps it until it is recorded.
pub struct Draft {
    pub path: PathBuf,
    pub text: String,
}

impl Draft {
    /// Remove the file.
    pub fn discard(&self) {
        // Nothing depends on it any more, and the person may have removed it.
        let _ = fs::remove_file(&self.path);
    }
}

/// Open the editor on an empty text with `note` under it. Return `None` when nothing
/// was written.
///
/// A file with anything written in it is never deleted here: a refusal says where it
/// is.
pub fn write(note: &str) -> Result<Option<Draft>> {
    let command = editor()?;
    let below = format!("{BORDER}\n\n{}\n", note.trim());
    let path = new_file(&format!("\n\n{below}"))
        .map_err(|error| Failure::new(format!("no file to write in: {error}")))?;
    let status = Command::new(&command[0]).args(&command[1..]).arg(&path).status();
    let status = status.map_err(|error| {
        // Nothing was written in it, so it may stay.
        let _ = fs::remove_file(&path);
        Failure::new(format!("the editor {} could not start: {error}.", command[0]))
    })?;
    let content = match fs::read(&path) {
        Ok(content) => content,
        // The person removed it, so there is no text.
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return fail(format!("{} cannot be read: {error}.", path.display()));
        }
    };
    let content = String::from_utf8_lossy(&content);
    if content.trim() == below.trim() {
        // Nothing was written in it, so it may stay.
        let _ = fs::remove_file(&path);
        return Ok(None);
    }
    let where_text_is = format!("The text is in {}.", path.display());
    if !status.success() {
        let code = exit_code(status);
        return fail(format!(
            "the editor ended with code {code}, so nothing was sent. {where_text_is}"
        ));
    }
    let text = content.split(BORDER).next().unwrap_or_default().trim();
    if text.is_empty() || !content.trim().ends_with(below.trim()) {
        return fail(format!(
            "the line in the file, or what is below it, was changed, so nothing was \
             sent. {where_text_is}"
        ));
    }
    Ok(Some(Draft { text: text.to_string(), path }))
}

/// Return the code of a program that ended, as a shell counts it for one that a signal
/// has ended.
fn exit_code(status: ExitStatus) -> i32 {
    status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or_default())
}

/// Make a file with that text, which only its owner can read.
fn new_file(text: &str) -> io::Result<PathBuf> {
    let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let name = format!("cwk-{:08x}.md", time.subsec_nanos() ^ process::id());
    let path = env::temp_dir().join(name);
    let mut file =
        OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path)?;
    file.write_all(text.as_bytes())?;
    Ok(path)
}

/// Return the program that the person has named, with its options, or a usual one.
fn editor() -> Result<Vec<String>> {
    for variable in ["VISUAL", "EDITOR"] {
        let named = env::var(variable).unwrap_or_default();
        let named = named.trim();
        if named.is_empty() {
            continue;
        }
        return match shlex::split(named) {
            Some(words) if !words.is_empty() => Ok(words),
            _ => fail(format!("{variable} cannot be read as a command: {named}")),
        };
    }
    let folders = env::var_os("PATH").unwrap_or_default();
    let is_there = |name: &&str| {
        env::split_paths(&folders).any(|folder| folder.join(name).is_file())
    };
    match USUAL_EDITORS.into_iter().find(is_there) {
        Some(name) => Ok(vec![name.to_string()]),
        None => fail("no editor is found. Name one in the EDITOR variable."),
    }
}
