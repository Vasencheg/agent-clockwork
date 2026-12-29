//! The home of the person and the folders in it.
//!
//! A variable of the environment can name another folder than the usual one. A relative
//! path in it does not count, as the XDG rules say.

use std::env;
use std::path::{Path, PathBuf};

use cwk_domain::failure::{Result, fail};

/// Return the home of the person.
pub fn home() -> Result<PathBuf> {
    match env::var_os("HOME").map(PathBuf::from).filter(|home| home.is_absolute()) {
        Some(home) => Ok(home),
        None => fail("HOME is not set, so your own settings cannot be found."),
    }
}

/// Return a path for a person to read, with `~` in the place of their home.
pub fn path_text(path: &Path) -> String {
    let in_home = home().ok().and_then(|home| path.strip_prefix(home).ok());
    match in_home {
        Some(rest) => Path::new("~").join(rest).display().to_string(),
        None => path.display().to_string(),
    }
}

/// Return the folder that a variable names, or else this one in the home. A relative
/// one does not count, as the XDG rules say.
pub fn folder_of_person(variable: &str, in_home: &str) -> Result<PathBuf> {
    let named = env::var_os(variable).map(PathBuf::from);
    match named.filter(|path| path.is_absolute()) {
        Some(folder) => Ok(folder),
        None => Ok(home()?.join(in_home)),
    }
}
