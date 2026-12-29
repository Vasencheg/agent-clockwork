//! Find the files of roles in a folder of this machine or in a repository of git.
//!
//! A repository is copied to a folder of its own, which is gone when its roles are read.
//! Nothing in it is run, and no program that git would run on its files.

use std::env;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use cwk_domain::failure::{Result, fail};
use cwk_domain::role_offer::RoleOffer;

use crate::store::{entries_of, file_failure, read_text};
use crate::{board_history, git, random, roles, store};

/// How much of a file is read to see whether it is one of a role.
const START_LENGTH: u64 = 64;

/// A clone of a repository, removed when it is no longer needed.
struct TemporaryClone {
    folder: PathBuf,
}

impl TemporaryClone {
    fn of(address: &str) -> Result<TemporaryClone> {
        let address = board_history::resolve_remote(address)?;
        let folder = env::temp_dir().join(format!("cwk-{}", random::session_name()?));
        fs::create_dir(&folder).map_err(|error| file_failure(&folder, &error))?;
        let clone = TemporaryClone { folder };
        let words = ["clone", "--quiet", "--depth", "1", "--no-checkout", "--"];
        git::output(&clone.folder, &[&words[..], &[&address, "."]].concat())?;
        // The repository can ask for a filter that the person has, such as `git-lfs`,
        // and a hook of the person can run at each checkout. This file counts most.
        let attributes = clone.folder.join(".git/info/attributes");
        store::write_changed(&attributes, "* -filter\n")?;
        let checkout = ["-c", "core.hooksPath=/dev/null", "checkout", "--quiet"];
        git::output(&clone.folder, &checkout)?;
        Ok(clone)
    }
}

impl Drop for TemporaryClone {
    fn drop(&mut self) {
        // What is left lies among the temporary files, which the system clears away.
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// Return the roles in a folder and in the folders beneath it. `source` is the path of a
/// folder or the address of a repository, and `inside` names a folder in it.
pub fn read(source: &str, inside: Option<&str>) -> Result<Vec<RoleOffer>> {
    let clone;
    let top = if Path::new(source).is_dir() {
        Path::new(source)
    } else {
        clone = TemporaryClone::of(source)?;
        &clone.folder
    };
    let whole =
        |path: &Path| path.canonicalize().map_err(|error| file_failure(path, &error));
    let top = whole(top)?;
    let folder = match inside {
        None => top.clone(),
        // A link in a repository of others can lead out of it.
        Some(name) => match whole(&top.join(name)) {
            Ok(folder) if folder.is_dir() && folder.starts_with(&top) => folder,
            _ => return fail(format!("there is no folder {name} in {source}.")),
        },
    };
    let mut offers = Vec::new();
    add_offers(&top, &folder, &mut offers)?;
    if offers.is_empty() {
        return fail(format!("there is no file of a role in {source}."));
    }
    Ok(offers)
}

/// Return whether a file has a header in JSON. That of other texts, such as skills, is
/// not in JSON.
fn is_role_file(path: &Path) -> Result<bool> {
    let mut start = Vec::new();
    let read = File::open(path)
        .and_then(|file| file.take(START_LENGTH).read_to_end(&mut start));
    read.map_err(|error| file_failure(path, &error))?;
    let start = String::from_utf8_lossy(&start);
    let header = start.trim_start().strip_prefix("---");
    Ok(header.is_some_and(|header| header.trim_start().starts_with('{')))
}

/// Add the roles in a folder and beneath it. Hidden folders and links are left out.
fn add_offers(top: &Path, folder: &Path, offers: &mut Vec<RoleOffer>) -> Result<()> {
    for path in entries_of(folder)? {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with('.') || path.is_symlink() {
            continue;
        }
        if path.is_dir() {
            add_offers(top, &path, offers)?;
        } else if name.ends_with(".md") {
            if !is_role_file(&path)? {
                continue;
            }
            let text = read_text(&path)?;
            let seen = |path: &Path| {
                path.strip_prefix(top).unwrap_or(path).display().to_string()
            };
            let role = roles::read_named(&seen(&path), &text)?;
            offers.push(RoleOffer { role, text, folder: seen(folder) });
        }
    }
    Ok(())
}
