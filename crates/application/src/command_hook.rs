//! Decide whether an agent may run a shell command.
//!
//! The agent program asks before each command. Refused are uses of git that the role
//! has no permission for, a merge the person did not agree to, and work on a stopped
//! task.

use std::path::Path;

use cwk_adapters::hook_call::{HookPayload, ShellCall};
use cwk_adapters::providers::adapter_of;
use cwk_adapters::settings::Settings;
use cwk_adapters::{git, git_line, roles, shell, store, worktrees};
use cwk_domain::actor::Actor;
use cwk_domain::board::Board;
use cwk_domain::conversation::Provider;
use cwk_domain::failure::{Failure, Result};
use cwk_domain::git_action::GitAction;
use cwk_domain::task::Task;

use crate::folders::Folders;
use crate::merge_request;

/// What an agent of a stopped task may still run, to look at its changes and commit.
const PROGRAMS_TO_COMMIT: [&str; 6] = ["cwk", "git", "cd", "grep", "head", "tail"];

/// The same for what is typed after `git`. The others change files or the branch.
const GIT_TO_COMMIT: [&str; 12] = [
    "",
    "add",
    "blame",
    "branch",
    "commit",
    "diff",
    "grep",
    "log",
    "ls-files",
    "rev-parse",
    "show",
    "status",
];

/// Checks the commands of one agent.
pub struct CommandHook<'a> {
    pub root: &'a Path,
    pub actor: &'a Actor,
    pub provider: Provider,
    /// The ID of its task, if it works on one.
    pub task: Option<&'a str>,
}

impl CommandHook<'_> {
    /// Return why the command that the program sent may not run, or `None` if it may.
    ///
    /// An agent program runs the command if its hook fails, so a use of git that needs
    /// permission is refused also where the board or the settings cannot be read. The
    /// programs ask for a command only, so a call without one is not understood, and
    /// what it would run is not known.
    pub fn refusal_of(&self, payload: &str) -> Result<Option<Failure>> {
        let payload = HookPayload::read(payload);
        let Some(call) = adapter_of(self.provider).shell_call(&payload) else {
            let because = "the command could not be read from the call of the hook, so it \
                           may not run. Tell the person that the agent program may \
                           have changed.";
            return Ok(Some(Failure::new(because)));
        };
        match self.check(&call) {
            Err(failure) if !git_line::git_actions(&call.line).is_empty() => {
                let because = format!("whether you may run it is not known: {failure}");
                Ok(Some(Failure::new(because)))
            }
            checked => checked,
        }
    }

    /// Return what the hook has to print so that the command is not run.
    pub fn answer(&self, because: &str) -> String {
        adapter_of(self.provider).refusal(because)
    }

    /// Do the same as `refusal_of`, or fail if that cannot be known.
    fn check(&self, call: &ShellCall) -> Result<Option<Failure>> {
        let board = match self.task {
            Some(_) => store::board(self.root)?,
            None => Board::new(Vec::new()),
        };
        let task = board.tasks().find(|task| Some(&*task.id.to_string()) == self.task);
        if let Some(Err(refusal)) = task.map(Task::check_may_run_commands)
            && !only_commits(&call.line)
        {
            return Ok(Some(refusal));
        }
        let actions = git_line::git_actions(&call.line);
        if actions.is_empty() {
            return Ok(None);
        }
        let roles = roles::read(self.root)?;
        let is_allowed =
            |action: &GitAction| self.actor.check_may_use_git(*action, &roles);
        if let Err(refusal) = actions.iter().try_for_each(is_allowed) {
            return Ok(Some(refusal));
        }
        let merges = [GitAction::Merge, GitAction::Rebase];
        match task.filter(|_| actions.iter().any(|action| merges.contains(action))) {
            Some(task) => self.check_merges(task, &board, call),
            None => Ok(None),
        }
    }

    /// Return why the merges of a command may not be made.
    fn check_merges(
        &self,
        task: &Task,
        board: &Board,
        call: &ShellCall,
    ) -> Result<Option<Failure>> {
        let settings = Settings::read(self.root)?;
        let base = settings.base()?;
        let folders = Folders::find(worktrees::project_of(self.root)?)?;
        let checkout = folders.checkout_of(task, board, &settings)?;
        let start = call.folder.as_deref().unwrap_or(".");
        let merges = git_line::merges(&call.line, start, |folder| {
            git::branch_in(&checkout.folder.join(folder))
        });
        for merge in merges.iter().filter(|merge| merge.may_reach(base)) {
            let checked =
                merge_request::request_of(task, board, base, &folders.project)
                    .and_then(|current| task.check_may_merge(merge, &current));
            if let Err(refusal) = checked {
                return Ok(Some(refusal));
            }
        }
        Ok(None)
    }
}

/// Return whether a line does no more than look at changes and commit them.
///
/// One without a program can still empty a file, as `> file` does.
fn only_commits(line: &str) -> bool {
    let programs = shell::programs(line);
    let subcommands = git_line::subcommands(line);
    !programs.is_empty()
        && programs.iter().all(|program| PROGRAMS_TO_COMMIT.contains(&program.as_str()))
        && subcommands
            .iter()
            .all(|subcommand| GIT_TO_COMMIT.contains(&subcommand.as_str()))
}
