//! Keep the board in git, on a branch of its own.
//!
//! The branch has no commit in common with the code, so nothing of the board gets into
//! the project. The folder of the board is a working tree on that branch, and each
//! change of the board is committed there. Nothing is ever sent: the person does that,
//! to the repository that they named for the board.

use std::fs;
use std::path::{Path, PathBuf};

use cwk_domain::failure::{Failure, Remedy, Result, fail};
use cwk_domain::names::BranchName;
use serde_json::Value;

use crate::git::{self, Checkout};
use crate::store::{entries_of, file_failure, lock_alone, read_text, write_text};
use crate::{recorded_failure, worktrees};

/// What the name of the branch begins with.
pub const BRANCH: &str = "agent-clockwork";

/// The folder of a board that was not given another name.
const USUAL_FOLDER: &str = ".agent-clockwork";

/// What git calls the repository that the board is sent to.
const REMOTE: &str = "agent-clockwork";

/// Says why the last change is not in git, while that is so.
pub(crate) const FAILURE_FILE: &str = "not-in-git.json";

/// How many files are named to git in one command.
const FILES_AT_ONCE: usize = 500;

/// The engine commits in its own name, and neither the hooks of the project nor the
/// ignored files of the person count.
const OF_ENGINE: [&str; 14] = [
    "-c",
    "user.name=agent-clockwork",
    "-c",
    "user.email=agent-clockwork@localhost",
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "core.excludesFile=/dev/null",
    "-c",
    "commit.gpgSign=false",
    "-c",
    "gc.auto=0",
    "-c",
    "maintenance.auto=false",
];

/// Return the branch for the board of a project. Several projects can be in one
/// repository, so the name says which one it is if the project is not at its top.
pub fn branch_for(project: &Checkout) -> Result<BranchName> {
    let inside = git::line(&project.folder, &["rev-parse", "--show-prefix"])?;
    let mut parts: Vec<&str> = vec![BRANCH];
    parts.extend(inside.split('/').filter(|part| !part.is_empty()));
    if project.board_name != USUAL_FOLDER {
        parts.push(&project.board_name);
    }
    let is_plain =
        |character: char| character.is_alphanumeric() || "-_".contains(character);
    let name = parts.join("-");
    let name: String = name
        .chars()
        .map(|character| if is_plain(character) { character } else { '-' })
        .collect();
    BranchName::new(name.trim_end_matches('-'))
}

/// Return whether the folder of the board is a working tree.
pub fn is_kept(root: &Path) -> bool {
    root.join(".git").is_file()
}

/// Put the folder of the board on its branch. Files that are missing come back from
/// there, and those that are here stay as they are.
pub fn attach(project: &Checkout, root: &Path, base: &BranchName) -> Result<()> {
    fs::create_dir_all(root).map_err(|error| file_failure(root, &error))?;
    if entry_of(root).is_some() {
        return Ok(());
    }
    let branch = branch_for(project)?;
    if !project.has_branch(&branch)? {
        make_branch(project, &branch)?;
    } else if project.fork_point(base, &branch).is_ok() {
        return fail(format!(
            "{branch} is a branch with your code, and the board would be kept on it. \
             Give that branch another name."
        ));
    }
    let entry = match known_entry(project, root, &branch)? {
        Some(entry) => entry,
        None => make_entry(project, root, &branch)?,
    };
    connect(root, &entry)?;
    run(root, &["read-tree", "HEAD"])?;
    let missing = run(root, &["ls-files", "--deleted", "-z"])?;
    let missing: Vec<&str> =
        missing.split('\0').filter(|name| !name.is_empty()).collect();
    // A line of the shell has a limit, and an old board has many files.
    for names in missing.chunks(FILES_AT_ONCE) {
        run(root, &[&["checkout-index", "--"], names].concat())?;
    }
    Ok(())
}

/// Commit what has changed on the board, if anything has.
pub fn save(root: &Path, message: &str) -> Result<()> {
    if entry_of(root).is_none() {
        let because = "the project was moved or copied, so the board is not kept in git any more.";
        return Err(Failure::new(because).with(Remedy::SetUpBoard));
    }
    // No other command is in the middle of a change then.
    let _lock = lock_alone(root)?;
    run(root, &["add", "--all"])?;
    if git::answer(root, &["diff", "--cached", "--quiet"])?.is_none() {
        run(root, &["commit", "--quiet", "--message", message])?;
    }
    Ok(())
}

/// Write down why the last change is not in git, or that it is.
pub fn record_outcome(root: &Path, outcome: Result<()>) -> Result<()> {
    let path = root.join(FAILURE_FILE);
    match outcome {
        Err(failure) => {
            write_text(&path, &recorded_failure::as_entry(&failure).to_string())
        }
        Ok(()) if path.is_file() => {
            fs::remove_file(&path).map_err(|error| file_failure(&path, &error))
        }
        Ok(()) => Ok(()),
    }
}

/// Return why the last change is not in git, or `None` if it is.
pub fn last_failure(root: &Path) -> Option<Failure> {
    let text = fs::read_to_string(root.join(FAILURE_FILE)).ok()?;
    let entry: Value = serde_json::from_str(&text).ok()?;
    let failure = recorded_failure::read(&entry)?;
    let because = format!("the last changes of the board are not in git: {failure}");
    Some(Failure { because, ..failure })
}

/// Return the address of a repository as git can use it from any folder. On this
/// machine there has to be one. Another machine is not asked.
pub fn resolve_remote(address: &str) -> Result<String> {
    // Git would look for a folder from the board, and the person named it from here.
    let nearby = fs::canonicalize(address).map(|path| path.display().to_string());
    // Git reads `host:path` as another machine, and `./a:b` as a folder.
    let host = address.split('/').next().and_then(|start| start.split_once(':'));
    let is_elsewhere = host.is_some_and(|(name, _)| !name.is_empty() && name != "file");
    if nearby.is_err() && is_elsewhere {
        return Ok(address.to_string());
    }
    let address = nearby.unwrap_or_else(|_| address.to_string());
    if git::output(Path::new("."), &["ls-remote", "--heads", "--", &address]).is_err() {
        return fail(format!("there is no git repository at '{address}'."));
    }
    Ok(address)
}

/// Name the repository that the board can be sent to. Nothing is sent.
pub fn set_remote(project: &Checkout, address: &str) -> Result<()> {
    let folder = &project.folder;
    let act = if remote_of(project)?.is_some() { "set-url" } else { "add" };
    git::output(folder, &["remote", act, REMOTE, address])?;
    let key = format!("branch.{}.pushRemote", branch_for(project)?);
    git::output(folder, &["config", &key, REMOTE]).map(drop)
}

/// Return the repository that the board can be sent to, if the person named one.
pub fn remote_of(project: &Checkout) -> Result<Option<String>> {
    let key = format!("remote.{REMOTE}.url");
    let address = git::answer(&project.folder, &["config", "--get", &key])?;
    Ok(address.map(|address| address.trim().to_string()))
}

fn run(folder: &Path, arguments: &[&str]) -> Result<String> {
    git::output(folder, &[&OF_ENGINE[..], arguments].concat())
}

/// Make a branch that has no commit in common with any other.
fn make_branch(project: &Checkout, branch: &BranchName) -> Result<()> {
    let folder = &project.folder;
    let empty = run(folder, &["hash-object", "-w", "-t", "tree", "/dev/null"])?;
    let begin = ["commit-tree", empty.trim(), "-m", "begin the board"];
    let commit = run(folder, &begin)?;
    let branch = branch.to_string();
    run(folder, &["branch", "--no-track", &branch, commit.trim()]).map(drop)
}

/// Return the entry that git has for the folder of the board. There is none where the
/// project was moved or copied: then the folder names the entry of another place.
fn entry_of(root: &Path) -> Option<PathBuf> {
    let link = fs::read_to_string(root.join(".git")).ok()?;
    let entry = root.join(link.trim().strip_prefix("gitdir: ")?);
    let link = fs::read_to_string(entry.join("gitdir")).ok()?;
    let link = fs::canonicalize(entry.join(link.trim())).ok()?;
    (link == fs::canonicalize(root.join(".git")).ok()?).then_some(entry)
}

/// Return the entry that git still has for the branch after the folder of the board was
/// deleted, or was moved with the project.
fn known_entry(
    project: &Checkout,
    root: &Path,
    branch: &BranchName,
) -> Result<Option<PathBuf>> {
    let head = format!("ref: refs/heads/{branch}");
    for entry in entries_of(&worktrees::common_git_folder(project)?.join("worktrees"))?
    {
        if !read_text(&entry.join("HEAD")).is_ok_and(|text| text.trim() == head) {
            continue;
        }
        let link = entry.join(read_text(&entry.join("gitdir"))?.trim());
        let folder = link.parent().unwrap_or(root);
        if worktrees::belongs_to(folder, &entry) {
            return fail(format!(
                "{branch} is open in {}, and git opens a branch in one folder only.",
                folder.display()
            ));
        }
        return Ok(Some(entry));
    }
    Ok(None)
}

/// Have git make an entry for the branch. Git makes none for a folder with files in it,
/// so an empty one is given to it, and the board takes its place.
fn make_entry(project: &Checkout, root: &Path, branch: &BranchName) -> Result<PathBuf> {
    let empty = root.join(branch.to_string());
    let name = empty.display().to_string();
    let add = ["worktree", "add", "--quiet", "--no-checkout", &name];
    run(&project.folder, &[&add[..], &[&branch.to_string()]].concat())?;
    let entry = PathBuf::from(git::line(&empty, &["rev-parse", "--absolute-git-dir"])?);
    fs::remove_dir_all(&empty).map_err(|error| file_failure(&empty, &error))?;
    Ok(entry)
}

/// Let the folder of the board and the entry of git name each other.
fn connect(root: &Path, entry: &Path) -> Result<()> {
    let root = fs::canonicalize(root).map_err(|error| file_failure(root, &error))?;
    let link = root.join(".git");
    write_text(&entry.join("gitdir"), &format!("{}\n", link.display()))?;
    write_text(&link, &format!("gitdir: {}\n", entry.display()))
}
