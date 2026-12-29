//! The templates of the texts for agents: those of the engine, and those that a board
//! has put in their place. How a template is filled in is in `domain/src/prompt.rs`.

use std::path::{Path, PathBuf};

use cwk_domain::failure::Result;
use cwk_domain::prompt::Templates;

use crate::assets;
use crate::store::{files_in, name_of, read_text};

/// Where the prompts are kept that agents were started with, seen from the board.
pub(crate) const DIRECTIVE_FOLDER: &str = "told";

/// What an agent is told when it continues its conversation.
pub const UPDATE_FOR_AGENT: &str = "again";

/// What an agent is told when it continues its conversation and its rules changed.
pub const UPDATE_AND_DIRECTIVE: &str = "continued";

/// What an agent is told when its task was stopped and files are not committed.
pub const STOPPED: &str = "stopped";

/// What a planner is told when others wait for it.
pub const CALLS_FOR_PLANNER: &str = "called";

/// What the agent in the room is told about a change on a task.
pub const CHANGES: &str = "changes";

/// What a planner is told when it is started again.
pub const PLANNER_RESTARTED: &str = "back";

/// All that an agent on a task reads first.
pub const DIRECTIVE: &str = "directive";

/// All that an agent in the room reads first.
pub const ROOM: &str = "room";

/// What the agent in the room is told when it continues its conversation.
pub const ROOM_RESUMED: &str = "returned";

/// What the agent in the room is told when the person comes in.
pub const PERSON_ENTERED: &str = "entered";

/// What an agent is told that has only a summary of its conversation left.
pub const SHORTENED: &str = "shortened";

/// What an agent is told whose whole prompt is too long for a hook.
pub const REREAD: &str = "reread";

/// The prompt of a role whose file names no other.
pub const ROLE: &str = "role";

/// Return the templates that count on a board.
pub fn read(root: &Path) -> Result<Templates> {
    let shipped = assets::prompts().into_iter();
    let mut templates: Templates =
        shipped.map(|(name, text)| (name, text.to_string())).collect();
    for path in files_in(&root.join("prompts"))? {
        templates.insert(name_of(&path), read_text(&path)?);
    }
    Ok(templates)
}

/// Return the file that a template is in.
pub fn source_of(root: &Path, name: &str) -> Result<PathBuf> {
    let file = format!("{name}.md");
    let own = root.join("prompts").join(&file);
    if own.is_file() {
        return Ok(own);
    }
    Ok(assets::folder()?.join("prompts").join(file))
}

/// Return the file with the whole prompt that an agent was started with.
pub fn directive_path(root: &Path, agent: &str) -> PathBuf {
    let root = root.canonicalize().unwrap_or(root.to_path_buf());
    root.join(DIRECTIVE_FOLDER).join(format!("{agent}.md"))
}
