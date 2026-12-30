//! Find and end agent programs by the marks they were started with.
//!
//! A terminal that is closed does not always end its agent: where the agent program is
//! a script that enters a container, only the script ends. The agent keeps the
//! environment it was started with, and that names its board and its task. On a system
//! without `/proc`, or where a container hides its programs, none is found.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::fd::OwnedFd;
use std::path::Path;
use std::process;
use std::time::{Duration, Instant};

use cwk_domain::conversation::Provider;
use cwk_domain::failure::{Result, fail};
use cwk_domain::variables;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;
use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};

use crate::providers;

/// Where the system lists its programs.
const PROCESSES: &str = "/proc";

/// How long an agent has to save its conversation and end by itself.
const END_TIME: Duration = Duration::from_secs(5);

/// How long an agent that was killed may take to end.
const KILL_TIME: Duration = Duration::from_secs(1);

/// Return whether an agent program runs on that task or in that room of a board.
pub fn is_there(root: &Path, agent: &str) -> bool {
    agent_processes(root).iter().any(|(_, name)| name == agent)
}

/// Return the tasks and rooms of a board where an agent program runs.
pub fn all(root: &Path) -> BTreeSet<String> {
    agent_processes(root).into_iter().map(|(_, name)| name).collect()
}

/// Return whether the agent that called this command was started by another agent. Both
/// have the same marks, and two agent programs are found above this one.
pub fn is_caller_inside_another() -> bool {
    let own = own_processes();
    own.into_iter().filter(|number| is_agent_program(*number)).count() > 1
}

/// End the agent programs on that task or in that room of a board.
pub fn end(root: &Path, agent: &str) -> Result<()> {
    // A handle stays with its program. A number alone may go to another one.
    let mut handles = BTreeMap::new();
    for (number, _) in agent_processes(root) {
        let pid = i32::try_from(number).ok().and_then(Pid::from_raw);
        let handle = pid.and_then(|pid| pidfd_open(pid, PidfdFlags::empty()).ok());
        handles.extend(handle.map(|handle| (number, handle)));
    }
    // Read again: a number may have changed hands before its handle was open.
    let ours: BTreeSet<u32> = agent_processes(root)
        .into_iter()
        .filter(|(_, name)| name == agent)
        .map(|(number, _)| number)
        .collect();
    handles.retain(|number, _| ours.contains(number));
    for (signal, limit) in [(Signal::TERM, END_TIME), (Signal::KILL, KILL_TIME)] {
        for handle in handles.values() {
            // One that has ended meanwhile needs no signal.
            let _ = pidfd_send_signal(handle, signal);
        }
        wait_for(&mut handles, limit);
    }
    if handles.is_empty() {
        return Ok(());
    }
    let numbers: Vec<String> = handles.keys().map(ToString::to_string).collect();
    fail(format!("process {} does not end", numbers.join(", ")))
}

/// Wait until the programs have ended, and leave those that have not.
fn wait_for(handles: &mut BTreeMap<u32, OwnedFd>, limit: Duration) {
    let end = Instant::now() + limit;
    while !handles.is_empty() {
        let remaining = end.saturating_duration_since(Instant::now());
        let remaining = Timespec {
            tv_sec: i64::try_from(remaining.as_secs()).unwrap_or(i64::MAX),
            tv_nsec: remaining.subsec_nanos().into(),
        };
        // The handle of a program can be read as soon as the program has ended.
        let waiting = handles.values().map(|handle| PollFd::new(handle, PollFlags::IN));
        let mut waiting: Vec<PollFd> = waiting.collect();
        match poll(&mut waiting, Some(&remaining)) {
            // A signal to this program, such as Ctrl+C. The agents keep their time.
            Err(Errno::INTR) => continue,
            Ok(count) if count > 0 => {}
            _ => return,
        }
        let has_ended: Vec<bool> =
            waiting.iter().map(|agent| !agent.revents().is_empty()).collect();
        let mut has_ended = has_ended.into_iter();
        handles.retain(|_, _| has_ended.next() != Some(true));
    }
}

/// Return the agent programs of a board with the name of their task or room, except
/// those that run this command.
///
/// All that an agent starts has its marks too, so the name of the program counts as
/// well: a server for terminals that an agent has started belongs to everybody.
fn agent_processes(root: &Path) -> Vec<(u32, String)> {
    let board = root.canonicalize().unwrap_or(root.to_path_buf());
    let own = own_processes();
    let mut agents = Vec::new();
    for entry in fs::read_dir(PROCESSES).into_iter().flatten().flatten() {
        let number = entry.file_name().to_str().and_then(|name| name.parse().ok());
        let Some(number) = number.filter(|number| !own.contains(number)) else {
            continue;
        };
        if !is_agent_program(number) {
            continue;
        }
        let marks = fs::read(entry.path().join("environ")).unwrap_or_default();
        let marked = mark(&marks, variables::BOARD);
        if marked.is_none_or(|marked| Path::new(&marked) != board) {
            continue;
        }
        let place = [variables::TASK, variables::ROOM]
            .into_iter()
            .filter_map(|name| mark(&marks, name))
            .find(|place| !place.is_empty());
        agents.extend(place.map(|place| (number, place)));
    }
    agents
}

fn is_agent_program(number: u32) -> bool {
    // A program that has ended meanwhile, or of another user, cannot be read.
    let name = fs::read_to_string(format!("{PROCESSES}/{number}/comm"));
    let name = name.unwrap_or_default();
    let is_named = |provider: &Provider| providers::binary(*provider) == name.trim();
    let provider = Provider::ALL.into_iter().find(is_named);
    provider.is_some_and(|provider| {
        providers::adapter_of(provider).is_agent(&words_after(number, name.trim()))
    })
}

/// Return the words that a program was started with, after its own name. A script has its
/// interpreter in front of that.
fn words_after(number: u32, name: &str) -> Vec<String> {
    let line = fs::read(format!("{PROCESSES}/{number}/cmdline")).unwrap_or_default();
    let line = String::from_utf8_lossy(&line);
    let is_name = |word: &&str| word.rsplit('/').next() == Some(name);
    line.split('\0')
        .skip_while(|word| !is_name(word))
        .skip(1)
        .map(str::to_string)
        .collect()
}

/// Return the value of a variable that a program was started with.
fn mark(environment: &[u8], name: &str) -> Option<String> {
    let entries = environment.split(|byte| *byte == 0);
    let value = |entry: &[u8]| {
        let value = entry.strip_prefix(name.as_bytes())?.strip_prefix(b"=")?;
        String::from_utf8(value.to_vec()).ok()
    };
    entries.filter_map(value).next_back()
}

/// Return this program and all that it was started by.
fn own_processes() -> BTreeSet<u32> {
    let mut own = BTreeSet::new();
    let mut next = Some(process::id());
    while let Some(number) = next.filter(|number| *number != 0) {
        if !own.insert(number) {
            break;
        }
        let stat = fs::read_to_string(format!("{PROCESSES}/{number}/stat"));
        // The name in brackets may hold spaces. The parent is the second word after it.
        next = stat.ok().and_then(|stat| {
            stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
        });
    }
    own
}
