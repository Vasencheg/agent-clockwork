//! Keep files with a task and find them again: logs, traces, captures. Each role has a
//! folder of its own beneath the task, so two roles can attach files of one name.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use cwk_domain::failure::{Result, fail};
use cwk_domain::names::{RoleName, TaskId};

use crate::store::{entries_of, file_failure};

/// One file, and the role that kept it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceFile {
    pub role: String,
    pub name: String,
    pub path: PathBuf,
}

/// Return the files kept with a task: `tasks/<id>/<role>/<name>`.
pub fn files_of(root: &Path, id: &TaskId) -> Result<Vec<EvidenceFile>> {
    let mut files = Vec::new();
    for role in entries_of(&root.join("tasks").join(id.to_string()))? {
        if role.is_dir() {
            let paths = entries_of(&role)?.into_iter().filter(|path| path.is_file());
            files.extend(paths.map(|path| EvidenceFile {
                role: last_part(&role),
                name: last_part(&path),
                path,
            }));
        }
    }
    Ok(files)
}

/// Keep a file with a task under `tasks/<id>/<role>/`, byte for byte, and return its name.
///
/// Another content under a name that is taken gets a number: a report may name the first.
pub fn save(
    root: &Path,
    id: &TaskId,
    role: &RoleName,
    name: &str,
    content: &[u8],
) -> Result<String> {
    if content.trim_ascii().is_empty() {
        return fail(format!(
            "'{name}' is empty, so it was not kept. Attach a file with content."
        ));
    }
    let is_kept =
        |character: char| character.is_alphanumeric() || "-_.".contains(character);
    let file: String = name
        .chars()
        .map(|character| if is_kept(character) { character } else { '_' })
        .collect();
    let file = file.trim_matches(['.', '_']);
    if file.is_empty() {
        return fail(format!(
            "'{name}' leaves nothing that can be a file name. What is kept is letters, \
             digits, dashes, underscores and dots."
        ));
    }
    let folder = root.join("tasks").join(id.to_string()).join(role.to_string());
    fs::create_dir_all(&folder).map_err(|error| file_failure(&folder, &error))?;
    let mut number = 1;
    loop {
        let candidate = numbered(file, number);
        let path = folder.join(&candidate);
        let new = OpenOptions::new().write(true).create_new(true).open(&path);
        match new.and_then(|mut new| new.write_all(content)) {
            Ok(()) => return Ok(candidate),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                let present =
                    fs::read(&path).map_err(|error| file_failure(&path, &error))?;
                if present == content {
                    return Ok(candidate);
                }
                number += 1;
            }
            Err(error) => return Err(file_failure(&path, &error)),
        }
    }
}

/// Return the name itself for 1, then `name-2.log`, `name-3.log` and so on.
fn numbered(file: &str, number: u32) -> String {
    match file.rsplit_once('.') {
        _ if number == 1 => file.to_string(),
        Some((stem, suffix)) => format!("{stem}-{number}.{suffix}"),
        None => format!("{file}-{number}"),
    }
}

fn last_part(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}
