//! The documents that a role opens when it needs an exact rule: those of the engine, and
//! those of a board in its folder `documents`. Their titles are the first headings of the
//! files.

use std::path::{Path, PathBuf};

use cwk_domain::document::{Document, DocumentMap};
use cwk_domain::failure::{Failure, Result, fail};
use cwk_domain::names::DocumentName;
use cwk_domain::role::ENGINE_PREFIX;

use crate::assets;
use crate::store::{file_failure, files_in, name_of, read_text};

const FOLDER: &str = "documents";

/// Return the documents for the roles of a board. An agent may stand in another folder,
/// so each has its whole path.
pub fn read(root: &Path) -> Result<DocumentMap> {
    let mut documents = DocumentMap::new();
    for (name, file) in files_of_board(root)? {
        // A role that names one with a name of the engine is told that there is none.
        if name.starts_with(ENGINE_PREFIX) {
            continue;
        }
        let path = file.canonicalize().map_err(|error| file_failure(&file, &error))?;
        let document = document(&name, &read_text(&path)?, &path);
        let name = DocumentName::new(&name).map_err(|failure| {
            Failure::new(format!("{}: {failure}", file.display()))
        })?;
        documents.insert(name, document);
    }
    let folder = assets::folder()?.join(FOLDER);
    for (name, text) in assets::documents() {
        let document = document(&name, text, &folder.join(format!("{name}.md")));
        documents.insert(DocumentName::new(&name)?, document);
    }
    Ok(documents)
}

/// Refuse a document of the board with a name that only the engine may give.
pub fn check_names(root: &Path) -> Result<()> {
    let mut names = files_of_board(root)?.into_iter().map(|(name, _)| name);
    match names.find(|name| name.starts_with(ENGINE_PREFIX)) {
        Some(name) => fail(format!(
            "the document {name} of this board has a name that begins with \
             `{ENGINE_PREFIX}`, as only those of the engine do. Rename it."
        )),
        None => Ok(()),
    }
}

/// Return the files of the documents of a board by their names. A link has its own name
/// and not that of the file it leads to, and hidden files are left out.
fn files_of_board(root: &Path) -> Result<Vec<(String, PathBuf)>> {
    let files = files_in(&root.join(FOLDER))?.into_iter();
    let named = files.map(|path| (name_of(&path), path));
    Ok(named.filter(|(name, _)| !name.starts_with('.')).collect())
}

/// Return a document with its first heading as its title.
fn document(name: &str, text: &str, path: &Path) -> Document {
    let title = text.lines().find_map(|line| line.strip_prefix("# "));
    let title = title.unwrap_or(name).trim().to_string();
    Document { title, location: path.display().to_string() }
}
