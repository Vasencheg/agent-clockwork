//! The folders that the engine makes for agents: one for all, or one for each branch.
//! Find them, make one, and remove those that are not needed.
//!
//! They are linked working trees of git. In the part of git that belongs to such a
//! folder alone, a file says which board made it and for which branch it is. A folder
//! without that file is a person's.

use std::fs;
use std::path::{Component, Path, PathBuf};

use cwk_domain::failure::{Result, fail};
use cwk_domain::names::BranchName;
use cwk_domain::worktree::folder_name;

use crate::folder_settings::FolderSettings;
use crate::git::{self, Checkout};
use crate::store::{entries_of, file_failure, read_text, without_dots};

/// The file with the board and the branch, a line for each. The second one is empty for
/// the folder that all branches share.
const RECORD_FILE: &str = "cwk-folder";

/// A folder that the engine made.
#[derive(Debug, Clone)]
pub struct AgentFolder {
    pub name: String,
    /// The top of the working tree. The project may be a folder in it.
    pub top: PathBuf,
    pub checkout: Checkout,
    /// `None` for the folder that all branches share.
    pub branch: Option<BranchName>,
    /// The file that says so.
    record: PathBuf,
}

/// Return the folder of the project, where the board is.
pub fn project_of(root: &Path) -> Result<Checkout> {
    let board = fs::canonicalize(root).map_err(|error| file_failure(root, &error))?;
    let name = board.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let folder = board.parent().unwrap_or(&board).to_path_buf();
    Ok(Checkout { folder, board_name: name })
}

/// Return the folders that the engine made for this board and that are still there.
pub fn folders_of(project: &Checkout) -> Result<Vec<AgentFolder>> {
    let mut folders = recorded(project)?;
    folders.retain(|folder| folder.top.is_dir());
    Ok(folders)
}

/// Return the folders that git has a record of, also those that a person removed.
fn recorded(project: &Checkout) -> Result<Vec<AgentFolder>> {
    let common = common_git_folder(project)?;
    let inside = git::line(&project.folder, &["rev-parse", "--show-prefix"])?;
    let board = recorded_name(project, &common);
    let mut folders = Vec::new();
    for entry in entries_of(&common.join("worktrees"))? {
        let record = entry.join(RECORD_FILE);
        if !record.is_file() {
            continue;
        }
        let text = read_text(&record)?;
        let (recorded_board, branch) =
            text.trim().split_once('\n').unwrap_or((text.trim(), ""));
        if Path::new(recorded_board) != board {
            continue;
        }
        let pointer = read_text(&entry.join("gitdir"))?;
        let link = without_dots(&entry.join(pointer.trim()));
        let Some(top) = link.parent() else {
            continue;
        };
        if top.is_dir() && !belongs_to(top, &entry) {
            continue;
        }
        folders.push(AgentFolder {
            name: top.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            top: top.to_path_buf(),
            checkout: project.at(top, &inside),
            branch: if branch.is_empty() {
                None
            } else {
                Some(BranchName::new(branch)?)
            },
            record,
        });
    }
    Ok(folders)
}

/// Return the folder of git that all working trees of the project share.
pub(crate) fn common_git_folder(project: &Checkout) -> Result<PathBuf> {
    let common = git::line(&project.folder, &["rev-parse", "--git-common-dir"])?;
    let common = project.folder.join(common);
    fs::canonicalize(&common).map_err(|error| file_failure(&common, &error))
}

/// Return where the board is, seen from git. It is the same after both were moved.
fn recorded_name(project: &Checkout, common: &Path) -> PathBuf {
    relative(&project.folder.join(&project.board_name), common)
}

/// Make a folder for a branch, or without one the folder that all branches share. It
/// is on the last commit of `base` then, and on no branch.
pub fn make(
    project: &Checkout,
    base: &BranchName,
    branch: Option<&BranchName>,
    settings: &FolderSettings,
) -> Result<Checkout> {
    let inside = git::line(&project.folder, &["rev-parse", "--show-prefix"])?;
    let inside_base = format!("{base}:{}", inside.trim_end_matches('/'));
    if !inside.is_empty()
        && git::output(&project.folder, &["cat-file", "-e", &inside_base]).is_err()
    {
        return fail(format!(
            "no folder was made, because {base} does not have {inside} yet. Commit the \
             project there first."
        ));
    }
    let top = path_for(project, branch, settings)?;
    if let Some(place) = top.parent() {
        fs::create_dir_all(place).map_err(|error| file_failure(place, &error))?;
    }
    let path = top.display().to_string();
    let start = format!("refs/heads/{base}");
    let made =
        git::output(&project.folder, &["worktree", "add", "--detach", &path, &start]);
    // A hook of the project can fail after the folder is made.
    if let Err(failure) = made
        && !top.join(".git").is_file()
    {
        return fail(format!("the folder {path} was not made: {failure}"));
    }
    let record = top.join(git::line(&top, &["rev-parse", "--git-path", RECORD_FILE])?);
    let common = common_git_folder(project)?;
    let board = recorded_name(project, &common);
    let branch = branch.map(ToString::to_string).unwrap_or_default();
    fs::write(&record, format!("{}\n{branch}\n", board.display()))
        .map_err(|error| file_failure(&record, &error))?;
    Ok(project.at(&top, &inside))
}

/// Return where the folder of a branch, or of all, is made. Outside of the project its
/// name begins with the prefix. Inside, git has to ignore the place, or it would take
/// the folder for new files.
fn path_for(
    project: &Checkout,
    branch: Option<&BranchName>,
    settings: &FolderSettings,
) -> Result<PathBuf> {
    let FolderSettings { place, prefix, .. } = settings;
    let project_top = git::line(&project.folder, &["rev-parse", "--show-toplevel"])?;
    let is_inside = place.starts_with(&project_top);
    let probe = place.join("x").display().to_string();
    if is_inside
        && git::answer(Path::new(&project_top), &["check-ignore", "-q", &probe])?
            .is_none()
    {
        return fail(format!(
            "no folder was made, because git does not ignore {}. Add it to \
             `.gitignore`, or set another `place` under [worktree].",
            place.display()
        ));
    }
    let linked = working_trees(project)?;
    let elsewhere =
        linked.iter().find(|(_, other)| branch.is_some() && other.as_ref() == branch);
    if let (Some((folder, _)), Some(branch)) = (elsewhere, branch) {
        let folder = folder.display();
        return fail(format!(
            "{branch} is open in {folder}, and git opens a branch in one folder only. \
             Commit what is there, then type `git -C {folder} switch --detach`."
        ));
    }
    let names = match branch {
        None => [prefix.clone(), format!("{prefix}-2")],
        Some(branch) => [false, true].map(|is_taken| {
            let name = folder_name(branch, is_taken);
            if is_inside { name } else { format!("{prefix}-{name}") }
        }),
    };
    let known: Vec<String> =
        recorded(project)?.into_iter().map(|folder| folder.name).collect();
    let is_free = |name: &&String| {
        let top = place.join(name);
        !top.exists()
            && !known.contains(name)
            && linked.iter().all(|other| other.0 != top)
    };
    match names.iter().find(is_free) {
        Some(name) => Ok(place.join(name)),
        None => fail(format!(
            "no folder was made, because {} exists.",
            place.join(&names[1]).display()
        )),
    }
}

/// Return all working trees that git knows with their branches, also those of people.
fn working_trees(project: &Checkout) -> Result<Vec<(PathBuf, Option<BranchName>)>> {
    let listed = git::output(&project.folder, &["worktree", "list", "--porcelain"])?;
    let mut trees = Vec::new();
    for entry in listed.split("\n\n") {
        let field = |name: &str| entry.lines().find_map(|line| line.strip_prefix(name));
        if let Some(top) = field("worktree ") {
            let branch = field("branch refs/heads/");
            let branch = branch.and_then(|name| BranchName::new(name).ok());
            trees.push((PathBuf::from(top), branch));
        }
    }
    Ok(trees)
}

/// Make git forget the folders that a person removed. One that was moved together with
/// the project is still there.
pub fn forget_missing(project: &Checkout, settings: &FolderSettings) -> Result<()> {
    for folder in recorded(project)?.iter().filter(|folder| !folder.top.is_dir()) {
        let top = folder.top.display().to_string();
        let moved = settings.place.join(&folder.name);
        if moved.is_dir() {
            return fail(format!(
                "{top} was moved to {}, and git does not know it. Type `git worktree \
                 repair {}`.",
                settings.place.display(),
                moved.display()
            ));
        }
        if let Err(failure) = git::remove_worktree(&project.folder, &top) {
            return fail(format!("{top} is gone, and git keeps it: {failure}"));
        }
    }
    Ok(())
}

/// Remove a folder. Its branch stays, and what git ignores goes with it. Git refuses
/// where other files are not committed.
pub fn remove(project: &Checkout, folder: &AgentFolder) -> Result<()> {
    let top = folder.top.display().to_string();
    match git::remove_worktree(&project.folder, &top) {
        Ok(()) => Ok(()),
        Err(failure) => fail(format!("{top} is not removed: {failure}")),
    }
}

/// Record the new name of a branch. Its folder stays where it is.
pub fn record_new_name(
    project: &Checkout,
    old: &BranchName,
    new: &BranchName,
) -> Result<()> {
    for folder in folders_of(project)? {
        if folder.branch.as_ref() == Some(old) {
            let text = read_text(&folder.record)?;
            let board = text.lines().next().unwrap_or_default();
            fs::write(&folder.record, format!("{board}\n{new}\n"))
                .map_err(|error| file_failure(&folder.record, &error))?;
        }
    }
    Ok(())
}

/// Return whether the folder is there and names that entry of git as its own. It does
/// not where the project was copied: then it is a folder of the other one.
pub(crate) fn belongs_to(top: &Path, entry: &Path) -> bool {
    let Ok(link) = fs::read_to_string(top.join(".git")) else {
        return false;
    };
    let pointer = link.trim().trim_start_matches("gitdir: ");
    let (named, entry) = (fs::canonicalize(top.join(pointer)), fs::canonicalize(entry));
    matches!((named, entry), (Ok(named), Ok(entry)) if named == entry)
}

/// Return where `path` is, seen from the folder `start`.
fn relative(path: &Path, start: &Path) -> PathBuf {
    let shared = path
        .components()
        .zip(start.components())
        .take_while(|(first, second)| first == second)
        .count();
    let ups = start.components().skip(shared).map(|_| Component::ParentDir);
    ups.chain(path.components().skip(shared)).collect()
}
