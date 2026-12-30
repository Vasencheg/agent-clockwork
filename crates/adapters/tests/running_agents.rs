//! Which agent programs are ended with a task. The agents here are small scripts.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

use cwk_adapters::running_agents;

/// Held while a script is written and started. A test that starts a program meanwhile
/// hands the open file on, and Linux runs no file that is open for writing.
static WRITING: Mutex<()> = Mutex::new(());

/// An empty board, and a program called `claude` beside it.
struct Stand {
    folder: PathBuf,
    agents: Vec<Child>,
}

impl Stand {
    fn new(name: &str) -> Stand {
        let folder = env::temp_dir().join(format!("cwk-{name}-{}", process::id()));
        fs::create_dir_all(folder.join("board")).unwrap();
        Stand { folder: folder.canonicalize().unwrap(), agents: Vec::new() }
    }

    fn board(&self) -> PathBuf {
        self.folder.join("board")
    }

    /// Start a program with its words on a task, and wait until it runs. Return its place
    /// in `agents`.
    fn start(&mut self, line: &str, task: &str, script: &str) -> usize {
        let mut words = line.split(' ');
        let path = self.folder.join(words.next().unwrap());
        let ready = self.folder.join(format!("{}-{task}", line.replace(' ', "-")));
        let text = format!("#!/bin/sh\n{script}\ntouch {}\nread _\n", ready.display());
        let writing = WRITING.lock();
        fs::write(&path, text).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        let mut command = Command::new(&path);
        command.args(words);
        command.env("CWK_BOARD", self.board()).env("CWK_TASK_ID", task);
        // It waits for a line that never comes.
        command.stdin(process::Stdio::piped());
        self.agents.push(command.spawn().unwrap());
        drop(writing);
        wait_for(&ready);
        self.agents.len() - 1
    }

    fn runs(&mut self, agent: usize) -> bool {
        self.agents[agent].try_wait().unwrap().is_none()
    }
}

impl Drop for Stand {
    fn drop(&mut self) {
        for agent in &mut self.agents {
            // Most of them have ended.
            let _ = agent.kill();
            let _ = agent.wait();
        }
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn wait_for(file: &Path) {
    let end = Instant::now() + Duration::from_secs(10);
    while !file.exists() {
        assert!(Instant::now() < end, "the stand-in did not start");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn only_the_agent_on_that_task_is_ended() {
    let mut stand = Stand::new("end");
    let wanted = stand.start("claude", "peb-1", "");
    let other_task = stand.start("claude", "peb-2", "");
    let other_program = stand.start("server", "peb-1", "");
    running_agents::end(&stand.board(), "peb-1").unwrap();
    assert!(!stand.runs(wanted));
    assert!(stand.runs(other_task) && stand.runs(other_program));
}

#[test]
fn the_server_of_a_window_is_no_agent() {
    let mut stand = Stand::new("server");
    let server = stand.start("opencode serve --stdio", "peb-1", "");
    assert!(!running_agents::is_there(&stand.board(), "peb-1"));
    let window = stand.start("opencode --auto", "peb-1", "");
    running_agents::end(&stand.board(), "peb-1").unwrap();
    assert!(stand.runs(server) && !stand.runs(window));
}

#[test]
fn an_agent_of_another_board_is_left_alone() {
    let mut stand = Stand::new("other");
    let agent = stand.start("claude", "peb-1", "");
    running_agents::end(&stand.folder, "peb-1").unwrap();
    assert!(stand.runs(agent));
}

#[test]
fn one_that_does_not_end_by_itself_is_killed() {
    let mut stand = Stand::new("kill");
    let agent = stand.start("agy", "peb-1", "trap '' TERM");
    running_agents::end(&stand.board(), "peb-1").unwrap();
    assert!(!stand.runs(agent));
}
