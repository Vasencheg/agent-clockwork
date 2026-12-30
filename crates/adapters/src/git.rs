//! Ask git about a folder and its branches, and clear away what is not needed any more.
//! The other modules about git call it through here.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use cwk_domain::contract::PathKind;
use cwk_domain::failure::{Failure, Result, fail};
use cwk_domain::names::BranchName;
use rustix::process::Signal;

use crate::brief_command::run_within;
use crate::store::{file_failure, lock_alone};

/// What the engine sets in git for a branch that it made. Git renames and deletes it
/// together with the branch.
const ENGINE_MARK: &str = ".cwk-made";

/// How long git may take. A hook of the project can wait for something for ever.
const LIMIT: Duration = Duration::from_secs(120);

/// How long git may take to remove a folder, which can hold a whole build.
const REMOVAL_LIMIT: Duration = Duration::from_secs(24 * 60 * 60);

/// The files of a repository that are not committed.
#[derive(Debug, Clone, Default)]
pub struct UncommittedChanges {
    /// Files that git tracks. Another branch may have another text in them.
    pub tracked: Vec<String>,
    /// New files that are not ignored. They stay on every branch.
    pub new: Vec<String>,
}

impl UncommittedChanges {
    /// Return all of them, the new ones last.
    pub fn all(mut self) -> Vec<String> {
        self.tracked.append(&mut self.new);
        self.tracked
    }
}

/// Return what a git command prints, or why it failed.
pub fn output(folder: &Path, arguments: &[&str]) -> Result<String> {
    let printed = bytes_within(LIMIT, folder, arguments)?;
    Ok(String::from_utf8_lossy(&printed).into_owned())
}

/// Remove the folder of a worktree.
pub fn remove_worktree(project: &Path, folder: &str) -> Result<()> {
    bytes_within(REMOVAL_LIMIT, project, &["worktree", "remove", folder]).map(drop)
}

/// Return what a git command prints, as it is: the name of a file need not be a text.
fn bytes_within(limit: Duration, folder: &Path, arguments: &[&str]) -> Result<Vec<u8>> {
    let result = run(limit, folder, arguments)?;
    if result.status.success() {
        Ok(result.stdout)
    } else {
        refusal(&result, arguments)
    }
}

fn run(limit: Duration, folder: &Path, arguments: &[&str]) -> Result<Output> {
    let mut command = Command::new("git");
    command.args(arguments).current_dir(folder);
    // They are set where a hook of git calls the engine, and name another folder.
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        command.env_remove(name);
    }
    match run_within(command, limit) {
        Ok(Some(result)) => Ok(result),
        Ok(None) => fail(format!(
            "git did not finish `{}` within {} seconds.",
            act_of(arguments),
            limit.as_secs()
        )),
        Err(error) => fail(format!("git could not be run: {error}")),
    }
}

/// Return the command of git, such as `push`, without the options before it.
fn act_of<'a>(arguments: &[&'a str]) -> &'a str {
    let mut words = arguments.iter();
    while let Some(word) = words.next() {
        if *word != "-c" {
            return word;
        }
        words.next();
    }
    ""
}

/// Fail with what git said when it refused a command.
fn refusal<T>(result: &Output, arguments: &[&str]) -> Result<T> {
    let message =
        if result.stderr.is_empty() { &result.stdout } else { &result.stderr };
    let because = String::from_utf8_lossy(message).trim().to_string();
    if because.is_empty() {
        return fail(format!("git refused `{}` and said nothing.", act_of(arguments)));
    }
    fail(because)
}

/// Return the one line that git prints, or why it failed.
pub fn line(folder: &Path, arguments: &[&str]) -> Result<String> {
    Ok(output(folder, arguments)?.trim_end_matches('\n').to_string())
}

/// Return what git prints, or `None` where it says no. It does so with the code 1, and
/// a fault of its own has another code.
pub fn answer(folder: &Path, arguments: &[&str]) -> Result<Option<String>> {
    let result = run(LIMIT, folder, arguments)?;
    match result.status.code() {
        Some(0) => Ok(Some(String::from_utf8_lossy(&result.stdout).into_owned())),
        Some(1) => Ok(None),
        _ => refusal(&result, arguments),
    }
}

/// Return the branch that a folder is on, or `None` without one.
pub fn branch_in(folder: &Path) -> Option<BranchName> {
    // Not `--short`: that gives `heads/x` where a tag has the same name.
    let name = line(folder, &["symbolic-ref", "--quiet", "HEAD"]).ok()?;
    BranchName::new(name.strip_prefix("refs/heads/")?).ok()
}

/// Return the file with the paths that git ignores in this clone only.
pub fn exclude_file(folder: &Path) -> Result<PathBuf> {
    let path = output(folder, &["rev-parse", "--git-path", "info/exclude"])
        .map_err(|failure| Failure::new(format!("{}: {failure}", folder.display())))?;
    Ok(folder.join(path.trim_end_matches('\n')))
}

/// Return whether git accepts the name for a branch.
pub fn is_branch_name(name: &BranchName) -> bool {
    is_yes(Path::new("."), &["check-ref-format", "--branch", &name.to_string()])
}

fn is_yes(folder: &Path, arguments: &[&str]) -> bool {
    output(folder, arguments).is_ok()
}

/// A folder of a project in git, and the name of the board, which is left out.
#[derive(Debug, Clone)]
pub struct Checkout {
    pub folder: PathBuf,
    pub board_name: String,
}

impl Checkout {
    /// Return the same project in another working tree. `inside` is the path from the
    /// top of the repository to the project, or empty.
    pub fn at(&self, top: &Path, inside: &str) -> Checkout {
        Checkout {
            folder: top.join(inside).components().collect(),
            board_name: self.board_name.clone(),
        }
    }

    /// Return the branch the folder is on, or `None` without one.
    pub fn current_branch(&self) -> Option<BranchName> {
        branch_in(&self.folder)
    }

    /// Return the files that are not committed, or why git cannot say.
    pub fn changes(&self) -> Result<UncommittedChanges> {
        let without_board = format!(":(exclude){}", self.board_name);
        let status = output(
            &self.folder,
            &[
                "--no-optional-locks",
                "status",
                "--porcelain",
                "-z",
                "--no-renames",
                "--untracked-files=all",
                "--",
                ":/",
                &without_board,
            ],
        );
        let mut changes = UncommittedChanges::default();
        for entry in status?.split('\0') {
            if let Some(name) = entry.get(3..) {
                let is_new = entry.starts_with("??");
                let files =
                    if is_new { &mut changes.new } else { &mut changes.tracked };
                files.push(name.to_string());
            }
        }
        Ok(changes)
    }

    /// Return whether there is a branch of that name. A fault of git is no answer.
    pub fn has_branch(&self, branch: &BranchName) -> Result<bool> {
        Ok(self.commit_of(branch)?.is_some())
    }

    /// Return the last commit of a branch, or `None` if there is no such branch.
    pub fn commit_of(&self, branch: &BranchName) -> Result<Option<String>> {
        self.commit_at(&format!("refs/heads/{branch}"))
    }

    /// Return the commit that a name stands for, or `None` if there is none.
    fn commit_at(&self, name: &str) -> Result<Option<String>> {
        let name = format!("{name}^{{commit}}");
        let commit =
            answer(&self.folder, &["rev-parse", "--verify", "--quiet", &name])?;
        Ok(commit.map(|commit| commit.trim().to_string()))
    }

    /// Return whether the commit is one of the branch.
    pub fn has_commit(&self, branch: &BranchName, commit: &str) -> Result<bool> {
        // Git calls it a fault if one of the two is not there.
        let (Some(commit), Some(last)) =
            (self.commit_at(commit)?, self.commit_of(branch)?)
        else {
            return Ok(false);
        };
        let asked = ["merge-base", "--is-ancestor", &commit, &last];
        Ok(answer(&self.folder, &asked)?.is_some())
    }

    /// Return whether `branch` has all commits of `other`.
    pub fn contains(&self, branch: &BranchName, other: &BranchName) -> Result<bool> {
        self.has_commit(branch, &format!("refs/heads/{other}"))
    }

    /// Return the branches with commits that `base` does not have.
    pub fn branches_beyond(&self, base: &BranchName) -> Result<BTreeSet<String>> {
        let without = format!("--no-merged=refs/heads/{base}");
        let format = "--format=%(refname:lstrip=2)";
        let names =
            output(&self.folder, &["for-each-ref", format, &without, "refs/heads/"])?;
        Ok(names.lines().map(str::to_string).collect())
    }

    /// Return what a branch that is gone is called now, if it was renamed in git.
    pub fn new_name_of(&self, old: &BranchName) -> Result<Option<BranchName>> {
        let renames = [
            "reflog",
            "show",
            "--branches",
            "--grep-reflog=^Branch: renamed ",
            "--format=%gD%x00%gs",
        ];
        let wanted = format!("Branch: renamed refs/heads/{old} to ");
        let renames = output(&self.folder, &renames)?;
        Ok(renames.lines().find_map(|rename| {
            let (entry, text) = rename.split_once('\0')?;
            let (branch, _) = entry.rsplit_once("@{")?;
            let branch = branch.strip_prefix("refs/heads/").unwrap_or(branch);
            text.starts_with(&wanted).then(|| BranchName::new(branch).ok())?
        }))
    }

    /// Return what a path of this project is on a branch, or `None` where it has none.
    pub fn path_on(&self, branch: &BranchName, path: &str) -> Option<PathKind> {
        let name = format!("refs/heads/{branch}:./{path}");
        match line(&self.folder, &["cat-file", "-t", &name]).as_deref() {
            Ok("blob") => Some(PathKind::File),
            Ok("tree") => Some(PathKind::Folder),
            _ => None,
        }
    }

    /// Return whether git ignores a path: then it is the same on every branch.
    pub fn ignores(&self, path: &str) -> bool {
        is_yes(&self.folder, &["check-ignore", "--quiet", "--", path])
    }

    /// Return the last commit that both branches have.
    pub fn fork_point(&self, base: &BranchName, branch: &BranchName) -> Result<String> {
        let (from, to) = (format!("refs/heads/{base}"), format!("refs/heads/{branch}"));
        match answer(&self.folder, &["merge-base", &from, &to])? {
            Some(commit) => Ok(commit.trim().to_string()),
            None => fail(format!("{branch} and {base} have no commit in common.")),
        }
    }

    /// Return whether a branch, or the files here for `None`, differ from a commit.
    pub fn has_difference(&self, start: &str, branch: Option<&BranchName>) -> bool {
        let branch = branch.map(|branch| format!("refs/heads/{branch}"));
        let mut arguments = vec!["diff", "--quiet", start];
        arguments.extend(branch.as_deref());
        arguments.push("--");
        !is_yes(&self.folder, &arguments)
    }

    /// Have git print that difference on the terminal, with its pager and colours.
    pub fn print_difference(
        &self,
        start: &str,
        branch: Option<&BranchName>,
        only_names: bool,
    ) -> Result<()> {
        let mut command = Command::new("git");
        command.arg("diff").current_dir(&self.folder);
        command.args(only_names.then_some("--name-status")).arg(start);
        command.args(branch.map(|branch| format!("refs/heads/{branch}"))).arg("--");
        let status = match command.status() {
            Ok(status) => status,
            Err(error) => return fail(format!("git could not be run: {error}")),
        };
        let pipe = Signal::PIPE.as_raw();
        // The reader has seen enough: `q` in the pager, or `| head`.
        let has_left =
            status.signal() == Some(pipe) || status.code() == Some(128 + pipe);
        if status.success() || has_left {
            return Ok(());
        }
        let code = status.code().or(status.signal()).unwrap_or_default();
        fail(format!("git ended `diff` with {code}."))
    }

    /// Return whether the folder is on a commit that no branch has, or may be: a folder
    /// that git cannot tell about is not to be removed.
    pub fn has_loose_commits(&self) -> bool {
        let holding = ["for-each-ref", "--count=1", "--contains", "HEAD", "refs/"];
        line(&self.folder, &holding).map_or(true, |holding| holding.is_empty())
    }

    /// Put the folder on a branch that exists.
    pub fn switch(&self, branch: &BranchName) -> Result<()> {
        output(&self.folder, &["switch", &branch.to_string()]).map(drop)
    }

    /// Make a branch that begins at `base`, and put the folder on it.
    pub fn make_branch(&self, branch: &BranchName, base: &BranchName) -> Result<()> {
        let (name, start) = (branch.to_string(), format!("refs/heads/{base}"));
        output(&self.folder, &["switch", "--no-track", "-c", &name, &start])?;
        let mark = format!("branch.{branch}{ENGINE_MARK}");
        output(&self.folder, &["config", &mark, "true"]).map(drop)
    }

    /// Take the folder off its branch, so that another folder can open it. The files
    /// stay as they are.
    pub fn leave_branch(&self) -> Result<()> {
        output(&self.folder, &["switch", "--detach"]).map(drop)
    }

    /// Commit these files, or without them all changed files that git tracks. Return
    /// the commit.
    pub fn commit(&self, message: &str, files: &[&str]) -> Result<String> {
        let folder = &self.folder;
        let unresolved = self.files_with_conflict_marks()?;
        if !unresolved.is_empty() {
            return fail(format!(
                "{} still has conflict marks. Resolve the conflict first.",
                unresolved.join(", ")
            ));
        }
        let without_board = format!(":(exclude){}", self.board_name);
        let mut stage = vec!["add", "--"];
        if files.is_empty() {
            stage = vec!["add", "-u", "--", ".", &without_board];
        }
        stage.extend(files);
        output(folder, &stage)?;
        if is_yes(folder, &["diff", "--cached", "--quiet"]) {
            let files = files.join(", ");
            let files = if files.is_empty() { "the tracked files" } else { &files };
            return fail(format!("no changes in {files}."));
        }
        output(folder, &["commit", "-m", message])?;
        match line(folder, &["rev-parse", "--short", "HEAD"]) {
            Ok(hash) if !hash.is_empty() => Ok(hash),
            _ => fail("the commit was made, but git did not return its hash."),
        }
    }

    /// Return the files of a merge whose conflicts are not resolved yet. Only those
    /// that git names are read: any other file may be about such marks.
    fn files_with_conflict_marks(&self) -> Result<Vec<String>> {
        let conflicted = ["diff", "--name-only", "--diff-filter=U", "-z", "--relative"];
        let names = bytes_within(LIMIT, &self.folder, &conflicted)?;
        let mut unresolved = Vec::new();
        for name in names.split(|byte| *byte == 0).filter(|name| !name.is_empty()) {
            if has_conflict_marks(&self.folder.join(OsStr::from_bytes(name)))? {
                unresolved.push(String::from_utf8_lossy(name).into_owned());
            }
        }
        Ok(unresolved)
    }

    /// Return the files at a path that git neither has nor ignores. There are none at a
    /// path outside of the repository, which git refuses. Any other fault of git shows
    /// in `changes`.
    pub fn new_files_at(&self, path: &str) -> Vec<String> {
        let asked = ["--literal-pathspecs", "ls-files", "--others"];
        let asked = [&asked[..], &["--exclude-standard", "-z", "--", path]].concat();
        let names = output(&self.folder, &asked).unwrap_or_default();
        let names = names.split('\0').filter(|name| !name.is_empty());
        names.map(ToString::to_string).collect()
    }

    /// Return whether the engine made the branch, and not a person.
    pub fn is_engine_branch(&self, branch: &BranchName) -> bool {
        let mark = format!("branch.{branch}{ENGINE_MARK}");
        is_yes(&self.folder, &["config", "--get", &mark])
    }

    /// Give a branch another name.
    pub fn rename_branch(&self, old: &BranchName, new: &BranchName) -> Result<()> {
        let (old, new) = (old.to_string(), new.to_string());
        output(&self.folder, &["branch", "-m", &old, &new]).map(drop)
    }

    /// Return the branches that the engine made.
    pub fn engine_branches(&self) -> Result<Vec<BranchName>> {
        let wanted = r"^branch\..*\.cwk-made$";
        let asked = ["config", "-z", "--name-only", "--get-regexp", wanted];
        let names = answer(&self.folder, &asked)?.unwrap_or_default();
        let branch = |name: &str| {
            let name = name.strip_prefix("branch.")?.strip_suffix(ENGINE_MARK)?;
            BranchName::new(name).ok()
        };
        Ok(names.split('\0').filter_map(branch).collect())
    }

    /// Delete a branch. Git refuses where a folder is on it.
    pub fn delete_branch(&self, branch: &BranchName) -> Result<()> {
        output(&self.folder, &["branch", "-D", &branch.to_string()]).map(drop)
    }

    /// Wait until no other command switches or changes the folder, and keep it so as
    /// long as the returned file is open.
    pub fn lock(&self) -> Result<File> {
        lock_alone(&self.folder)
    }

    /// Return whether the folder has repositories of its own in it.
    pub fn has_submodules(&self) -> bool {
        let path = line(&self.folder, &["rev-parse", "--git-path", "modules"]);
        path.is_ok_and(|path| self.folder.join(path).is_dir())
    }
}

/// Return whether a file has the marks that git leaves at a conflict.
fn has_conflict_marks(path: &Path) -> Result<bool> {
    let text = match fs::read(path) {
        Ok(text) => text,
        // The conflict was resolved by deleting the file.
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(file_failure(path, &error)),
    };
    let is_mark =
        |line: &[u8]| line.starts_with(b"<<<<<<< ") || line.starts_with(b">>>>>>> ");
    Ok(text.split(|byte| *byte == b'\n').any(is_mark))
}
