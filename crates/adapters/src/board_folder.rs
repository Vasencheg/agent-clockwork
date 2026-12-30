//! Make the folder of a new board. On a board that is there, only what is missing is
//! added.

use std::fs;
use std::path::{Path, PathBuf, absolute};

use cwk_domain::failure::{Result, fail};
use cwk_domain::names::TaskPrefix;

use crate::git::Checkout;
use crate::{
    board_history, folder_settings, ignored, motor, prompts, reserved_resources,
    room_file, settings_file, settings_record, store,
};

const FOLDERS: [&str; 5] = ["tasks", "proposals", "resources", "roles", "documents"];

/// What belongs to this machine and this moment, and is not kept in git.
const NOT_KEPT: [&str; 7] = [
    settings_file::FILE_NAME,
    room_file::FILE,
    reserved_resources::FILE_NAME,
    board_history::FAILURE_FILE,
    folder_settings::DEFAULT_PLACE,
    motor::FOLDER,
    prompts::DIRECTIVE_FOLDER,
];

/// Make a board at `root` for the project around it.
///
/// Work starts from the branch that the project is on, unless the settings name one.
/// Without `prefix`, that of the settings stays, or one is made from the name of the
/// project.
pub fn create(root: &Path, prefix: Option<&TaskPrefix>) -> Result<()> {
    let project = project_around(root)?;
    let is_new = !settings_record::has_base(root)?;
    let branch = match project.current_branch() {
        Some(branch) if project.has_branch(&branch)? => Some(branch),
        _ => None,
    };
    if is_new && branch.is_none() {
        return fail(format!(
            "{} is not on a branch of git with a commit, and work starts from there. In \
             a new project type `git init`, then commit.",
            project.folder.display()
        ));
    }
    for folder in FOLDERS {
        let folder = root.join(folder);
        fs::create_dir_all(&folder)
            .map_err(|error| store::file_failure(&folder, &error))?;
    }
    ignored::keep_out_of_project(
        &project.folder,
        &project.board_name,
        "the board records work in progress and is not part of the work.",
    )?;
    // The slash means the top of the board: a role can have such a name too.
    let not_kept = NOT_KEPT.map(|name| format!("/{name}"));
    // A file that is being written when another command commits.
    let not_kept = not_kept.iter().map(String::as_str).chain(["*.writing"]);
    ignored::add_lines(
        &root.join(ignored::FILE_NAME),
        "this belongs to the machine and is not kept in git.",
        &not_kept.collect::<Vec<_>>(),
    )?;
    if let Some(branch) = branch.filter(|_| is_new) {
        settings_record::record_base(root, &branch)?;
    }
    let name = project.folder.file_name().unwrap_or_default().to_string_lossy();
    match prefix {
        Some(prefix) => settings_record::record_prefix(root, prefix),
        None if settings_record::has_prefix(root)? => Ok(()),
        None => settings_record::record_prefix(root, &TaskPrefix::for_project(&name)),
    }
}

/// Return the project that a board is in, or will be in.
fn project_around(root: &Path) -> Result<Checkout> {
    let path = absolute(root).map_err(|error| store::file_failure(root, &error))?;
    let path = path.canonicalize().unwrap_or_else(|_| {
        // The board is not there yet, but the folder around it is.
        let folder = path.parent().and_then(|folder| folder.canonicalize().ok());
        let name = path.file_name().map(PathBuf::from).unwrap_or_default();
        folder.map(|folder| folder.join(name)).unwrap_or(path)
    });
    let board_name =
        path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let folder = path.parent().unwrap_or(&path).to_path_buf();
    Ok(Checkout { folder, board_name })
}
