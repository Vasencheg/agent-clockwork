//! Agents as plain processes without a terminal. The engine starts them and does not
//! follow them: this host is for tests.

use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::Duration;

use cwk_domain::agent_status::AgentStatus;
use cwk_domain::failure::{Result, fail};

use super::{Host, Launch};
use crate::{brief_command, running_agents};

/// How long a program may take to answer a short question.
const TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug)]
pub struct Process;

impl Host for Process {
    fn as_text(&self) -> &'static str {
        "process"
    }

    fn is_installed(&self) -> bool {
        true
    }

    fn answer_of(&self, words: &[&str]) -> Result<String> {
        let mut command = Command::new(words[0]);
        command.args(&words[1..]);
        brief_command::answer_of(command, TIMEOUT)
    }

    fn attach_command(&self, _: &str) -> Option<Vec<String>> {
        None
    }

    /// An agent has the environment of the command that started it.
    fn environment_hint(&self) -> Option<&'static str> {
        None
    }

    /// It goes on after the terminal of this command is closed, because `setsid` takes it
    /// out of there.
    fn start(&self, launch: &Launch) -> Result<()> {
        let mut command = Command::new("setsid");
        command.args(&launch.command).current_dir(launch.folder);
        command.envs(launch.environment.iter().map(|(name, value)| (name, value)));
        match command.spawn() {
            Ok(mut agent) => {
                // A program that has ended stays in the list of the system until its
                // parent asks about it.
                thread::spawn(move || agent.wait());
                Ok(())
            }
            Err(error) => fail(format!(
                "could not run 'setsid', which starts agents without a terminal: \
                 {error}."
            )),
        }
    }

    fn status_of(&self, agent: &str, _: &Path) -> AgentStatus {
        AgentStatus::Untracked {
            because: format!(
                "process does not track the agents it starts, so the state of {agent} is \
                 unknown. Choose another host under [host] in settings."
            ),
        }
    }

    fn send_text(&self, agent: &str, _: &str) -> Result<()> {
        fail(format!(
            "process cannot send messages to a running agent, so {agent} was not told."
        ))
    }

    fn stop(&self, agent: &str, board: &Path) -> Result<()> {
        running_agents::end(board, agent)
    }
}
