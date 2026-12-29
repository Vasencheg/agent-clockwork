//! Answer the agent programs that call the engine from their hooks. What is printed is
//! read by a program, so it is not wrapped or coloured.

use std::env;
use std::io::{self, Read};

use cwk_application::command_hook::CommandHook;
use cwk_application::session_hook::SessionHook;
use cwk_domain::conversation::Provider;
use cwk_domain::failure::{Failure, Result};
use cwk_domain::variables;
use cwk_presenters::refusal;

use crate::arguments::{self, Arguments};
use crate::console::Console;
use crate::prompt_writer::PromptWriter;

/// Take note of a conversation that an agent begins or goes on in.
pub fn answer_start(console: &Console, arguments: &Arguments) -> Result<bool> {
    let agent = arguments.text("id").map(ToString::to_string);
    let Some(agent) = agent.or_else(arguments::own_terminal) else {
        // A person started the program for themselves.
        return Ok(true);
    };
    let root = arguments.board.as_path();
    let rules = env::var(variables::RULES).unwrap_or_default();
    let writer = &PromptWriter { root };
    let hook = SessionHook { root, provider: provider(arguments)?, writer };
    console.print_raw(&hook.answer(&agent, &payload()?, &rules)?);
    Ok(true)
}

/// Print a refusal if the agent may not run a command, or nothing if it may.
pub fn answer_command(console: &Console, arguments: &Arguments) -> Result<bool> {
    let actor = &arguments.actor()?;
    let (root, provider) = (arguments.board.as_path(), provider(arguments)?);
    let agent = arguments::own_terminal();
    let hook = CommandHook { root, actor, provider, task: agent.as_deref() };
    if let Some(failure) = hook.refusal_of(&payload()?)? {
        console.print_raw(&hook.answer(&refusal::for_agent(&failure)));
    }
    Ok(true)
}

fn provider(arguments: &Arguments) -> Result<Provider> {
    let name = arguments.needed("agent")?;
    Provider::from_text(name)
        .ok_or_else(|| Failure::new(format!("'{name}' is not a known agent")))
}

/// Return what the program sends.
fn payload() -> Result<String> {
    let mut bytes = Vec::new();
    io::stdin()
        .read_to_end(&mut bytes)
        .map_err(|error| Failure::new(format!("the input cannot be read: {error}")))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
