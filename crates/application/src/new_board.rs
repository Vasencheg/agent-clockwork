//! Start a board for a project. The files themselves are made in
//! `adapters/src/board_folder.rs`, and those of the engine in `adapters/src/assets.rs`.

use std::path::Path;

use cwk_adapters::settings::Settings;
use cwk_adapters::{
    assets, board_folder, board_history, environment, push_guard, worktrees,
};
use cwk_domain::failure::Result;
use cwk_domain::names::{BranchName, TaskPrefix};

/// What there is for a project after its board was started.
pub struct StartedBoard {
    /// The branch that work starts from.
    pub base: BranchName,
    pub prefix: TaskPrefix,
    /// The branch that the board is kept on.
    pub board_branch: BranchName,
    /// Whether a push of all branches would leave that one out.
    pub is_guarded: bool,
    /// The repository that the board can be sent to, if the person named one.
    pub remote: Option<String>,
    /// How many roles come with the engine.
    pub role_count: usize,
    /// The folder with the roles, skills and documents of the engine.
    pub engine_files: String,
}

/// Make a board, or add what is missing to one that is there. The files of the engine
/// are written too, because agents open them. `remote` is the repository that the board
/// can be sent to. Without it, the one that was named before stays.
pub fn create(
    root: &Path,
    prefix: Option<&TaskPrefix>,
    remote: Option<&str>,
) -> Result<StartedBoard> {
    // Asked first: a refusal leaves no half of a board behind.
    let remote = remote.map(board_history::resolve_remote).transpose()?;
    board_folder::create(root, prefix)?;
    assets::unpack()?;
    let settings = Settings::read(root)?;
    let project = worktrees::project_of(root)?;
    board_history::attach(&project, root, settings.base()?)?;
    if let Some(address) = &remote {
        board_history::set_remote(&project, address)?;
    }
    board_history::save(root, "set up the board")?;
    board_history::record_outcome(root, Ok(()))?;
    Ok(StartedBoard {
        board_branch: board_history::branch_for(&project)?,
        is_guarded: push_guard::install(&project)?,
        remote: board_history::remote_of(&project)?,
        base: settings.base()?.clone(),
        prefix: settings.prefix()?.clone(),
        role_count: assets::roles().len(),
        engine_files: environment::path_text(&assets::folder()?),
    })
}
