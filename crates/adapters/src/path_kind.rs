//! Tell whether a name is a file or a folder on the disk. A promised file is checked
//! with it before a task is handed over.

use std::path::Path;

use cwk_domain::contract::PathKind;

/// Return what `name` is, seen from `folder`, or `None` where there is nothing.
pub fn of(folder: &Path, name: &str) -> Option<PathKind> {
    let path = folder.join(name);
    if name.trim().is_empty() {
        None
    } else if path.is_file() {
        Some(PathKind::File)
    } else if path.is_dir() {
        Some(PathKind::Folder)
    } else {
        None
    }
}
