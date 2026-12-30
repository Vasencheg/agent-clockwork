//! Keep one motor for each board, start it in the background, and ask it to stop.
//!
//! A motor is asked to stop and not killed: if it ended between the start of an agent
//! and the record of it, the board would be wrong.

use std::env;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use chrono::{Local, SecondsFormat};
use cwk_domain::failure::{Failure, Result, fail};
use cwk_domain::motor::MotorStatus;
use rustix::process::setsid;
use serde_json::{Value, json};

use crate::store::file_failure;
use crate::{ignored, random, recorded_failure};

/// Where the files of the motor are, in the folder of the board.
pub(crate) const FOLDER: &str = "motor";

/// Locked by the motor as long as it lives.
const LOCK_FILE: &str = "held";

/// Its presence asks the motor to stop.
const STOP_FILE: &str = "stop";

/// What a motor in the background prints. Each start empties it.
const LOG_FILE: &str = "log";

/// Why the last motor in the background did not begin.
const FAILED_START_FILE: &str = "not-started.json";

/// Names one start in the background, so that the motor it began is known by its lock.
const START_NAME: &str = "CWK_MOTOR_NAMED";

/// How often it is looked whether the motor is to stop.
const POLL_TIME: Duration = Duration::from_millis(250);

/// How often a lock is tried or looked at again.
const RETRY_TIME: Duration = Duration::from_millis(50);

/// How long a motor in the background has to begin.
const START_TIME: Duration = Duration::from_secs(15);

/// How long a motor has to end its round and stop.
const STOP_TIME: Duration = Duration::from_secs(20);

/// Return what runs on the board, or `None` if nothing does.
///
/// A motor holds a lock on the file as long as it lives. The system frees the lock when
/// the program ends, however it ends, so an old file cannot be taken for a motor.
pub fn running(root: &Path) -> Option<MotorStatus> {
    let details = lock_details(root)?;
    let since = details["since"].as_str();
    let numbers = (details["slots"].as_u64(), details["every"].as_u64());
    match (since, numbers) {
        (Some(since), (Some(slots), Some(interval))) => {
            Some(MotorStatus::Running { since: since.to_string(), slots, interval })
        }
        _ => Some(MotorStatus::SingleRound),
    }
}

/// Return what the motor wrote into its lock, or `None` if none holds it.
fn lock_details(root: &Path) -> Option<Value> {
    let path = root.join(FOLDER).join(LOCK_FILE);
    match File::open(&path).ok()?.try_lock_shared() {
        Err(TryLockError::WouldBlock) => {}
        _ => return None,
    }
    let text = fs::read_to_string(&path).unwrap_or_default();
    // The lock is there a moment before the text is.
    Some(serde_json::from_str(&text).unwrap_or_default())
}

/// Return the time of this place, as a motor writes down when it began.
pub fn local_time() -> String {
    Local::now().to_rfc3339_opts(SecondsFormat::Secs, false)
}

/// Return the time of day for a line of the log of the motor.
pub fn time_of_day() -> String {
    Local::now().format("%H:%M:%S").to_string()
}

/// The lock that keeps one motor on a board. It is held until this is dropped.
pub struct MotorLock {
    folder: PathBuf,
    file: File,
}

impl MotorLock {
    /// Take the lock, or return `None` if another motor has it.
    pub fn take(root: &Path, status: &MotorStatus) -> Result<Option<MotorLock>> {
        let folder = root.join(FOLDER);
        fs::create_dir_all(&folder).map_err(|error| file_failure(&folder, &error))?;
        let why = "one machine's running motor.";
        ignored::add_lines(&folder.join(ignored::FILE_NAME), why, &["*"])?;
        let path = folder.join(LOCK_FILE);
        let file = OpenOptions::new().append(true).create(true).open(&path);
        let mut file = file.map_err(|error| file_failure(&path, &error))?;
        if !is_locked_now(&file) {
            return Ok(None);
        }
        let _ = fs::remove_file(folder.join(STOP_FILE));
        let mut details = match status {
            MotorStatus::SingleRound => json!({}),
            MotorStatus::Running { since, slots, interval } => {
                json!({ "since": since, "slots": slots, "every": interval })
            }
        };
        details["named"] = env::var(START_NAME).unwrap_or_default().into();
        file.set_len(0)
            .and_then(|()| file.write_all(details.to_string().as_bytes()))
            .map_err(|error| file_failure(&path, &error))?;
        Ok(Some(MotorLock { folder, file }))
    }

    /// Return whether the file that is locked is still the one on the board. If not,
    /// the board was removed or made anew.
    pub fn is_intact(&self) -> bool {
        let current = fs::metadata(self.folder.join(LOCK_FILE));
        let held = self.file.metadata();
        matches!((current, held), (Ok(current), Ok(held)) if current.ino() == held.ino())
    }

    /// Wait until the next round. Return whether there is to be one.
    pub fn wait(&self, time: Duration, is_interrupted: &AtomicBool) -> bool {
        let start = Instant::now();
        while self.is_intact()
            && !is_interrupted.load(Ordering::SeqCst)
            && !self.folder.join(STOP_FILE).exists()
        {
            let remaining = time.saturating_sub(start.elapsed());
            if remaining.is_zero() {
                return true;
            }
            thread::sleep(remaining.min(POLL_TIME));
        }
        false
    }
}

/// Lock the file, and wait shortly if a command only looks at it. Another motor is not
/// waited for: this one would take its place when it stops.
fn is_locked_now(file: &File) -> bool {
    for _ in 0..10 {
        if file.try_lock().is_ok() {
            return true;
        }
        if file.try_lock_shared().is_err() || file.unlock().is_err() {
            return false;
        }
        thread::sleep(RETRY_TIME);
    }
    false
}

/// Return the file with what the motor in the background prints.
pub fn log(root: &Path) -> PathBuf {
    root.join(FOLDER).join(LOG_FILE)
}

/// Return where this motor writes what it does, or `None` if it runs in a terminal.
pub fn log_of_this_motor(root: &Path) -> Option<PathBuf> {
    env::var_os(START_NAME).map(|_| log(root))
}

/// Write down why the motor did not begin, for the program that waits for it. A motor in
/// the foreground has none.
pub fn record_failed_start(root: &Path, failure: &Failure) {
    if let Ok(name) = env::var(START_NAME) {
        let entry = json!({
            "named": name, "failure": recorded_failure::as_entry(failure),
        });
        // If this fails too, the one that waits names the log.
        let path = root.join(FOLDER).join(FAILED_START_FILE);
        let _ = fs::write(path, entry.to_string());
    }
}

/// Return why the motor of this start did not begin, if it wrote that down.
fn failed_start(root: &Path, name: &str) -> Option<Failure> {
    let path = root.join(FOLDER).join(FAILED_START_FILE);
    let entry: Value = serde_json::from_str(&fs::read_to_string(&path).ok()?).ok()?;
    if entry["named"] != *name {
        return None;
    }
    let _ = fs::remove_file(&path);
    recorded_failure::read(&entry["failure"])
}

/// Start this program again with the words of a command that runs the motor, and wait
/// until it has the lock of the board.
pub fn start_in_background(root: &Path, words: &[String]) -> Result<()> {
    let folder = root.join(FOLDER);
    fs::create_dir_all(&folder).map_err(|error| file_failure(&folder, &error))?;
    let log_path = log(root);
    let log_file =
        File::create(&log_path).map_err(|error| file_failure(&log_path, &error))?;
    let errors =
        log_file.try_clone().map_err(|error| file_failure(&log_path, &error))?;
    let name = random::uuid()?;
    let program = env::current_exe().map_err(|error| {
        Failure::new(format!("could not find this program: {error}"))
    })?;
    let child = Command::new(&program)
        .args(words)
        .env(START_NAME, &name)
        .current_dir(root.parent().unwrap_or(root))
        .stdin(Stdio::null())
        .stdout(log_file)
        .stderr(errors)
        .spawn();
    let mut child = child.map_err(|error| {
        Failure::new(format!("could not run {}: {error}.", program.display()))
    })?;
    let start = Instant::now();
    while start.elapsed() < START_TIME {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(failed_start(root, &name).unwrap_or_else(|| {
                let code = status.code().unwrap_or(-1);
                let log = log_path.display();
                Failure::new(format!("it ended at once with {code}. See {log}."))
            }));
        }
        if lock_details(root).is_some_and(|details| details["named"] == *name) {
            return Ok(());
        }
        thread::sleep(RETRY_TIME);
    }
    if lock_details(root).is_some_and(|details| details["named"] == *name) {
        return Ok(());
    }
    // It would begin later, after the person was told that it did not.
    let _ = child.kill().and_then(|()| child.wait());
    fail(format!(
        "it has not begun after {} seconds. See {}.",
        START_TIME.as_secs(),
        log_path.display()
    ))
}

/// Leave the terminal if this motor was started for the background, so that it goes on
/// after the terminal is closed.
pub fn leave_terminal() {
    if env::var_os(START_NAME).is_some() {
        // It fails only for a program that leads its group, and this one does not.
        let _ = setsid();
    }
}

/// Ask the motor to stop. Return whether it did, or is still in its round.
pub fn stop(root: &Path) -> Result<bool> {
    let path = root.join(FOLDER).join(STOP_FILE);
    File::create(&path).map_err(|error| file_failure(&path, &error))?;
    let start = Instant::now();
    while running(root).is_some() {
        if start.elapsed() >= STOP_TIME {
            return Ok(false);
        }
        thread::sleep(RETRY_TIME);
    }
    Ok(true)
}
