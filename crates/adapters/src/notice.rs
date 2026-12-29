//! Show the person a notice on their desktop, with the command from the settings. The
//! engine knows no desktop, so without a command in the settings nothing is shown.

use std::process::Command;
use std::time::Duration;

use cwk_domain::failure::{Result, fail};

use crate::brief_command::run_in_own_group;

/// How long the command may take.
const LIMIT: Duration = Duration::from_secs(10);

/// Run the command with the text as its last word. An empty command shows nothing.
pub fn send(command: &[String], text: &str) -> Result<()> {
    let Some((program, words)) = command.split_first() else {
        return Ok(());
    };
    let mut started = Command::new(program);
    started.args(words).arg(text);
    let output = match run_in_own_group(started, LIMIT) {
        Ok(Some(output)) => output,
        Ok(None) => {
            return fail(format!(
                "the notification was not sent: {program} took over {} seconds.",
                LIMIT.as_secs()
            ));
        }
        Err(error) => {
            return fail(format!(
                "the notification was not sent: {program} could not run: {error}."
            ));
        }
    };
    if output.status.success() {
        return Ok(());
    }
    let printed =
        [output.stderr, output.stdout].into_iter().find(|bytes| !bytes.is_empty());
    let message =
        String::from_utf8_lossy(&printed.unwrap_or_default()).trim().to_string();
    let code = output.status.code().unwrap_or(-1).to_string();
    fail(format!(
        "the notification was not sent: {program} said: {}",
        if message.is_empty() { code } else { message }
    ))
}
