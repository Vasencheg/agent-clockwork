//! The files that come with the engine: roles, skills, documents and texts for agents.
//!
//! They are part of the program itself, so that it is one file to copy. An agent opens
//! some of them by path, so they are also written to a folder of the person.

use std::path::{Path, PathBuf};

use cwk_domain::digest::digest_of;
use cwk_domain::failure::{Failure, Result};
use include_dir::{Dir, include_dir};

use crate::store::write_changed;
use crate::{environment, version};

static ASSETS: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../assets");

/// How much of the digest of the files stands in the name of their folder.
const DIGEST_LENGTH: usize = 8;

/// Return the names of the roles and the texts of their files.
pub fn roles() -> Vec<(String, &'static str)> {
    markdown_files("roles")
}

/// Return the names of the templates for prompts and their texts.
pub fn prompts() -> Vec<(String, &'static str)> {
    markdown_files("prompts")
}

/// Return the names of the documents and their texts.
pub fn documents() -> Vec<(String, &'static str)> {
    markdown_files("documents")
}

/// Return the names of the skills. Each is a folder with a file `SKILL.md`.
pub fn skill_names() -> Vec<String> {
    let skills = ASSETS.get_dir("skills").into_iter().flat_map(Dir::dirs);
    let skills = skills.filter(|skill| skill.contains(skill.path().join("SKILL.md")));
    skills.map(|skill| name_of(skill.path())).collect()
}

/// Return the files of a skill by their path in its folder, with their texts.
pub fn files_of_skill(name: &str) -> Vec<(String, &'static str)> {
    let top = Path::new("skills").join(name);
    let mut files = Vec::new();
    let mut folders: Vec<&Dir> = ASSETS.get_dir(&top).into_iter().collect();
    while let Some(folder) = folders.pop() {
        folders.extend(folder.dirs());
        for file in folder.files() {
            let path = file.path().strip_prefix(&top).unwrap_or(file.path());
            let text = file.contents_utf8().unwrap_or_default();
            files.push((path.display().to_string(), text));
        }
    }
    files.sort();
    files
}

/// Return the text that shows every setting there is.
pub fn settings_example() -> Result<&'static str> {
    let file = ASSETS.get_file("settings.example.toml");
    let text = file.and_then(|file| file.contents_utf8());
    text.ok_or_else(|| Failure::new("the engine was built without its example."))
}

/// Return the folder with the files of this engine. It is in `agent-clockwork`, where the
/// person has the data of their programs. An engine with other files has another folder:
/// agents that were started by this one still read here after it was replaced.
pub fn folder() -> Result<PathBuf> {
    let data = environment::folder_of_person("XDG_DATA_HOME", ".local/share")?;
    let mut files = Vec::new();
    add_files(&ASSETS, &mut files);
    files.sort_unstable();
    let texts = files.iter().map(|(name, text)| format!("{name}\0{text}\0"));
    let digest = digest_of(&texts.collect::<String>());
    let name = format!("{}-{}", version::NUMBER, &digest[..DIGEST_LENGTH]);
    Ok(data.join("agent-clockwork").join(name))
}

/// Write the files to that folder where they are missing or different. Return whether
/// any was written.
pub fn unpack() -> Result<bool> {
    let folder = folder()?;
    let mut files = Vec::new();
    add_files(&ASSETS, &mut files);
    let mut has_written = false;
    for (name, text) in files {
        has_written |= write_changed(&folder.join(name), text)?;
    }
    Ok(has_written)
}

/// Add the files in a folder and beneath it, by their path among the assets.
fn add_files(folder: &Dir<'static>, files: &mut Vec<(String, &'static str)>) {
    for file in folder.files() {
        let text = file.contents_utf8().unwrap_or_default();
        files.push((file.path().display().to_string(), text));
    }
    for inner in folder.dirs() {
        add_files(inner, files);
    }
}

fn markdown_files(folder: &str) -> Vec<(String, &'static str)> {
    let files = ASSETS.get_dir(folder).into_iter().flat_map(Dir::files);
    let files = files.filter(|file| {
        file.path().extension().is_some_and(|extension| extension == "md")
    });
    let text = files.filter_map(|file| {
        file.contents_utf8().map(|text| (name_of(file.path()), text))
    });
    text.collect()
}

fn name_of(path: &Path) -> String {
    crate::store::name_of(path)
}
