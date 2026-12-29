//! `cwk room`: open the terminal of the planner, or of the agent on a task.
//!
//! The command becomes the program of the terminal. So leaving the terminal ends the
//! command and not the agent.

use std::os::unix::process::CommandExt;
use std::process::Command;

use cwk_application::room_keeper::RoomKeeper;
use cwk_domain::failure::{Result, fail};
use cwk_domain::names::{RoleName, TaskId};
use cwk_presenters::theme;

use crate::acting;
use crate::arguments::Arguments;
use crate::console::Console;
use crate::prompt_writer::PromptWriter;
use crate::unpack;

/// Open a terminal: that of the agent on a task if one is named, or else the room.
pub fn open(console: &Console, arguments: &Arguments) -> Result<bool> {
    match arguments.text("id") {
        Some(id) => open_task(console, arguments, id),
        None => open_room(console, arguments),
    }
}

fn open_room(console: &Console, arguments: &Arguments) -> Result<bool> {
    let root = arguments.board.as_path();
    unpack(console)?;
    let keeper = RoomKeeper { root, writer: &PromptWriter { root } };
    let role = arguments.text("role").filter(|role| !role.is_empty());
    let role = role.map(RoleName::new).transpose()?;
    let room =
        keeper.enter(&arguments.actor()?, role.as_ref(), arguments.has("fresh"))?;
    if console.is_interactive() {
        return attach(&room.attach_command);
    }
    console.print_line(theme::success(&format!("{} is in the room", room.role)));
    console.print_line(theme::note("to open it, run `cwk room` in a terminal"));
    Ok(true)
}

fn open_task(console: &Console, arguments: &Arguments, id: &str) -> Result<bool> {
    let command = acting::actions(arguments)?.terminal_of(&TaskId::new(id)?)?;
    if console.is_interactive() {
        return attach(&command);
    }
    console.print_line(theme::success(&format!("an agent is running on {id}")));
    let how = format!("to open it, run `cwk room --id {id}` in a terminal");
    console.print_line(theme::note(&how));
    Ok(true)
}

/// Let the program of the terminal take the place of this one.
fn attach(command: &[String]) -> Result<bool> {
    let [program, words @ ..] = command else {
        return Ok(false);
    };
    // This only comes back if the program could not be started.
    let error = Command::new(program).args(words).exec();
    fail(format!("could not run '{program}': {error}"))
}
