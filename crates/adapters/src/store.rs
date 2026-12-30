//! The tasks, proposals and resources of a board in its folders.
//!
//! The folder is locked while it is read or written, so that a change of several files
//! is seen as a whole or not at all. The lock is not held while a change is decided: a
//! file that was changed meanwhile is found when it is saved, and then
//! nothing is written.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::process;

use cwk_domain::board::Board;
use cwk_domain::change::Change;
use cwk_domain::failure::{Failure, Remedy, Result};
use cwk_domain::proposal::ProposalMap;
use cwk_domain::resource::ResourceMap;

use crate::{proposal_file, resource_file, task_file};

const TASKS: &str = "tasks";
const PROPOSALS: &str = "proposals";
const RESOURCES: &str = "resources";

/// A board as it was read, to decide on a change and to save it.
pub struct Store {
    pub board: Board,
    pub proposals: ProposalMap,
    /// What this board declares itself.
    pub resources: ResourceMap,
    root: PathBuf,
    /// The text of each file as it was read.
    texts: BTreeMap<PathBuf, String>,
}

impl Store {
    /// Read all of a board.
    pub fn read(root: &Path) -> Result<Store> {
        let _lock = lock_shared(root)?;
        let mut texts = BTreeMap::new();
        let tasks = read_files(root, TASKS, task_file::read, &mut texts)?;
        let proposals = read_files(root, PROPOSALS, proposal_file::read, &mut texts)?;
        let resources = read_files(root, RESOURCES, resource_file::read, &mut texts)?;
        Ok(Store {
            board: Board::new(tasks),
            proposals: by_id(proposals, |item| item.id.clone()),
            resources: by_id(resources, |item| item.id.clone()),
            root: root.to_path_buf(),
            texts,
        })
    }

    /// Write a change, or nothing if one of its files is not as it was read.
    pub fn save(&self, change: &Change) -> Result<()> {
        let file = |folder: &str, id: &dyn ToString| {
            self.root.join(folder).join(format!("{}.md", id.to_string()))
        };
        // Tasks go first: a proposal names the task that it became.
        let mut files = Vec::new();
        for task in &change.tasks {
            files.push((file(TASKS, &task.id), Some(task_file::write(task))));
        }
        for proposal in &change.proposals {
            let text = proposal_file::write(proposal);
            files.push((file(PROPOSALS, &proposal.id), Some(text)));
        }
        for resource in &change.resources {
            let text = resource_file::write(resource);
            files.push((file(RESOURCES, &resource.id), Some(text)));
        }
        for id in &change.undeclared {
            files.push((file(RESOURCES, id), None));
        }
        let _lock = lock_alone(&self.root)?;
        self.check_unchanged(files.iter().map(|(path, _)| path))?;
        write_all(&files)
    }

    /// Refuse files that were changed, made or removed since they were read.
    fn check_unchanged<'a>(
        &self,
        paths: impl Iterator<Item = &'a PathBuf>,
    ) -> Result<()> {
        let mut changed = Vec::new();
        for path in paths {
            let current = if path.exists() { Some(read_text(path)?) } else { None };
            if current.as_ref() != self.texts.get(path) {
                changed.push(name_of(path));
            }
        }
        if changed.is_empty() {
            return Ok(());
        }
        changed.sort();
        let changed = changed.join(", ");
        let because = format!("{changed} changed on disk since it was read.");
        Err(Failure::new(because).with(Remedy::RunAgain))
    }
}

fn by_id<Id: Ord, T>(items: Vec<T>, id_of: fn(&T) -> Id) -> BTreeMap<Id, T> {
    items.into_iter().map(|item| (id_of(&item), item)).collect()
}

/// Return all tasks.
pub fn board(root: &Path) -> Result<Board> {
    Ok(Board::new(read_folder(root, TASKS, task_file::read)?))
}

/// Return the tasks that can be read, and why the others cannot. It is for showing a
/// board: nothing is decided on one with tasks missing.
pub fn readable_board(root: &Path) -> Result<(Board, Vec<Failure>)> {
    let _lock = lock_shared(root)?;
    let (mut tasks, mut failures) = (Vec::new(), Vec::new());
    for path in files_in(&root.join(TASKS))? {
        match read_file(&path, TASKS, task_file::read) {
            Ok((task, _)) => tasks.push(task),
            Err(failure) => failures.push(failure),
        }
    }
    Ok((Board::new(tasks), failures))
}

/// Return all proposals.
pub fn proposals(root: &Path) -> Result<ProposalMap> {
    let proposals = read_folder(root, PROPOSALS, proposal_file::read)?;
    Ok(by_id(proposals, |item| item.id.clone()))
}

/// Return what is declared on this board.
pub fn resources(root: &Path) -> Result<ResourceMap> {
    let declared = read_folder(root, RESOURCES, resource_file::read)?;
    Ok(by_id(declared, |item| item.id.clone()))
}

/// Read one folder of a board, while no command writes to it.
fn read_folder<T>(
    root: &Path,
    folder: &str,
    read: fn(&str) -> Result<T>,
) -> Result<Vec<T>> {
    // The lock ends when `_lock` goes out of scope, at the end of this function.
    let _lock = lock_shared(root)?;
    read_files(root, folder, read, &mut BTreeMap::new())
}

/// Read every file of a folder and keep its text. The first that cannot be read ends it.
fn read_files<T>(
    root: &Path,
    folder: &str,
    read: fn(&str) -> Result<T>,
    texts: &mut BTreeMap<PathBuf, String>,
) -> Result<Vec<T>> {
    let mut items = Vec::new();
    for path in files_in(&root.join(folder))? {
        let (item, text) = read_file(&path, folder, read)?;
        items.push(item);
        texts.insert(path, text);
    }
    Ok(items)
}

/// Read one file of a folder of the board. Return what it says, and its text.
fn read_file<T>(
    path: &Path,
    folder: &str,
    read: fn(&str) -> Result<T>,
) -> Result<(T, String)> {
    let text = read_text(path)?;
    match read(&text) {
        Ok(item) => Ok((item, text)),
        Err(failure) => {
            let name = name_of(path);
            Err(Failure::new(format!("{folder}/{name}.md cannot be read: {failure}")))
        }
    }
}

/// Return the name of a file without its suffix.
pub fn name_of(path: &Path) -> String {
    path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

fn lock_shared(folder: &Path) -> Result<File> {
    let locked = File::open(folder).and_then(|file| file.lock_shared().map(|()| file));
    locked.map_err(|error| file_failure(folder, &error))
}

/// Hold a folder alone as long as the returned file is open.
pub fn lock_alone(folder: &Path) -> Result<File> {
    let locked = File::open(folder).and_then(|file| file.lock().map(|()| file));
    locked.map_err(|error| file_failure(folder, &error))
}

/// Return what the system says about a file or a folder, with its name.
pub fn file_failure(path: &Path, error: &io::Error) -> Failure {
    Failure::new(format!("{}: {error}", path.display()))
}

/// Make a folder of a board if it is missing. The board itself is not made: one that
/// was removed stays removed.
pub fn make_folder(folder: &Path) -> Result<()> {
    match fs::create_dir(folder) {
        // Another command may make it at the same time.
        Err(error) if error.kind() != ErrorKind::AlreadyExists => {
            Err(file_failure(folder, &error))
        }
        _ => Ok(()),
    }
}

/// Write a file in a folder of a board, which is made if it is missing.
pub fn write_in_folder(path: &Path, text: &str) -> Result<()> {
    if let Some(folder) = path.parent() {
        make_folder(folder)?;
    }
    write_text(path, text)
}

/// Write all of these files, or remove those without a text. If one fails, the others
/// are put back as they were.
pub fn write_all(files: &[(PathBuf, Option<String>)]) -> Result<()> {
    let mut before = Vec::new();
    for (path, _) in files {
        let text = if path.exists() { Some(read_text(path)?) } else { None };
        before.push((path, text));
    }
    for (position, (path, text)) in files.iter().enumerate() {
        let Err(failure) = write_or_remove(path, text.as_deref()) else {
            continue;
        };
        let mut because = failure.because;
        for (path, text) in &before[..position] {
            if let Err(failure) = write_or_remove(path, text.as_deref()) {
                because.push_str(&format!(" And it was not put back: {failure}"));
            }
        }
        return Err(Failure { because, ..failure });
    }
    Ok(())
}

fn write_or_remove(path: &Path, text: Option<&str>) -> Result<()> {
    match text {
        Some(text) => write_in_folder(path, text),
        None if path.exists() => {
            fs::remove_file(path).map_err(|error| file_failure(path, &error))
        }
        None => Ok(()),
    }
}

/// Write a file so that no reader sees half of it: a new one takes its place.
pub fn write_text(path: &Path, text: &str) -> Result<()> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let unfinished = path.with_file_name(format!("{name}.{}.writing", process::id()));
    let written =
        fs::write(&unfinished, text).and_then(|()| fs::rename(&unfinished, path));
    written.map_err(|error| {
        // The fault is told below. What is left of the new file is only in the way.
        let _ = fs::remove_file(&unfinished);
        file_failure(path, &error)
    })
}

/// Write a file where it is missing or has another text. Return whether it was written.
pub fn write_changed(path: &Path, text: &str) -> Result<bool> {
    if path.is_file() && read_text(path)? == text {
        return Ok(false);
    }
    let folder = path.parent().unwrap_or(path);
    fs::create_dir_all(folder).map_err(|error| file_failure(folder, &error))?;
    write_text(path, text).map(|()| true)
}

/// Return the `.md` files of a folder by name, or none if there is no such folder.
pub fn files_in(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut files = entries_of(folder)?;
    files.retain(|path| path.extension().is_some_and(|suffix| suffix == "md"));
    Ok(files)
}

/// Return what is in a folder by name, or nothing if there is no such folder.
pub fn entries_of(folder: &Path) -> Result<Vec<PathBuf>> {
    if !folder.exists() {
        return Ok(Vec::new());
    }
    let failure = |error| file_failure(folder, &error);
    let mut paths = Vec::new();
    for entry in fs::read_dir(folder).map_err(failure)? {
        paths.push(entry.map_err(failure)?.path());
    }
    paths.sort();
    Ok(paths)
}

/// Return the text of a file, or a failure that names the file.
pub fn read_text(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|error| file_failure(path, &error))
}

/// Return a path without `.` and, where the folder above is named, without `..`. It is
/// not looked up, so it does not have to be there.
pub fn without_dots(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for part in path.components() {
        let last = plain.components().next_back();
        match (part, last) {
            (Component::CurDir, _)
            | (Component::ParentDir, Some(Component::RootDir)) => {}
            (Component::ParentDir, Some(Component::Normal(_))) => {
                plain.pop();
            }
            _ => plain.push(part),
        }
    }
    plain
}
