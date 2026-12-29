//! Run a command that ends soon, such as git or a question to a host, and wait for its
//! output, but not without a limit. An agent is started elsewhere, because it does not
//! end by itself.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::os::unix::process::CommandExt;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use cwk_domain::failure::{Result, fail};
use rustix::fs::{MemfdFlags, memfd_create};

/// How long a command is left before it is looked at again.
const POLL_INTERVAL: Duration = Duration::from_millis(2);

/// Return what a command prints, or the line in which it says why it failed.
pub fn answer_of(command: Command, limit: Duration) -> Result<String> {
    let output = match run_in_own_group(command, limit) {
        Ok(Some(output)) => output,
        Ok(None) => return fail(format!("no answer in {} s", limit.as_secs())),
        Err(error) => return fail(error.to_string()),
    };
    let printed = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if output.status.success() {
        return Ok(printed);
    }
    let errors = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let message = if errors.is_empty() { printed } else { errors };
    match message.lines().last() {
        Some(line) => fail(line.trim()),
        None => fail(format!("exit code {}", output.status.code().unwrap_or(-1))),
    }
}

/// Run a command that a Ctrl+C at this one does not end: `hc` may start a server, which
/// has to stay.
pub fn run_in_own_group(
    mut command: Command,
    limit: Duration,
) -> io::Result<Option<Output>> {
    command.process_group(0);
    run_within(command, limit)
}

/// Run a command, or return `None` if it does not end in time. Its output goes to files
/// in memory and not to pipes: a program that it leaves behind would keep those open,
/// and a command that prints much would wait for its reader.
pub fn run_within(mut command: Command, limit: Duration) -> io::Result<Option<Output>> {
    let (printed, errors) = (memory_file()?, memory_file()?);
    command
        .stdin(Stdio::null())
        .stdout(printed.try_clone()?)
        .stderr(errors.try_clone()?);
    let mut child = command.spawn()?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            let (stdout, stderr) = (content_of(printed)?, content_of(errors)?);
            return Ok(Some(Output { status, stdout, stderr }));
        }
        if start.elapsed() > limit {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        thread::sleep(POLL_INTERVAL);
    }
}

/// Return an empty file that is on no disk and has no name.
fn memory_file() -> io::Result<File> {
    Ok(memfd_create("cwk", MemfdFlags::CLOEXEC)?.into())
}

/// Return all that was written to a file.
fn content_of(mut file: File) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(0))?;
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}
