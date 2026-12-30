//! Terminals of `hc`, the program of `herdr-core`. Each agent has one that is named
//! after its task, and a person can open it.
//!
//! One server holds the terminals of all boards, so each has a label with its board.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{env, fs};

use cwk_domain::agent_status::{AgentStatus, BlockReason};
use cwk_domain::failure::{Failure, Result, fail};
use serde_json::Value;

use super::{Host, Launch};
use crate::brief_command::{self, run_in_own_group};
use crate::running_agents;

/// How long `hc` may take to answer.
const TIMEOUT: Duration = Duration::from_secs(30);

/// The same for a message: `hc` waits while a person types in the terminal.
const SEND_TIMEOUT: Duration = Duration::from_secs(75);

/// The time in which an agent begins its first turn. Until then `hc` can say that it is
/// idle.
const START_TIME: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub struct HerdrCore;

impl Host for HerdrCore {
    fn as_text(&self) -> &'static str {
        "herdr-core"
    }

    fn is_installed(&self) -> bool {
        is_on_path("hc")
    }

    /// Ask something of the place where agents run. This command may be in another one,
    /// and would answer about the wrong programs.
    fn answer_of(&self, words: &[&str]) -> Result<String> {
        let mut command = hc(&["exec"]);
        command.args(words);
        brief_command::answer_of(command, TIMEOUT).map_err(|failure| {
            let refusal = last_json(&failure.because);
            let refusal = refusal.as_ref().and_then(HcRefusal::read);
            refusal.map_or(failure, |refusal| Failure::new(refusal.because))
        })
    }

    fn attach_command(&self, agent: &str) -> Option<Vec<String>> {
        Some(["hc", "attach", agent].map(ToString::to_string).to_vec())
    }

    /// Its server has the environment of the terminal where it was started.
    fn environment_hint(&self) -> Option<&'static str> {
        Some(
            "If it works in your terminal, restart the server from there: `hc server \
             stop`, then `hc server start`. That ends what runs in it.",
        )
    }

    /// Start a program in a terminal of its own that no window has to show.
    fn start(&self, launch: &Launch) -> Result<()> {
        let board = resolved(launch.board).display().to_string();
        let mut command =
            hc(&["run", "--bg", "--json", "--name", launch.agent, "--cwd"]);
        command
            .arg(launch.folder)
            // Otherwise it would end with the terminal that this command is typed in.
            .arg("--no-parent")
            .args(["--label", &format!("role={}", launch.role)])
            .args(["--label", &format!("board={board}")])
            // The server of `hc` starts it, so the variables go through `env`.
            .args(["--", "env"])
            .args(
                launch
                    .environment
                    .iter()
                    .map(|(name, value)| format!("{name}={value}")),
            )
            .args(&launch.command);
        let answer = ask(command, TIMEOUT)?;
        if let Some(refusal) = answer.refusal() {
            return fail(format!("hc refused to start it: {}", refusal.because));
        }
        if !answer.is_success {
            return fail(answer.unexplained());
        }
        if answer.json.is_none_or(|json| json.get("address").is_none()) {
            return fail(
                "hc came back saying nothing this understands. It names the terminal it \
                 made, and this answer has no name in it.",
            );
        }
        Ok(())
    }

    /// Ask `hc` about one terminal. It holds those of all boards, so one that belongs to
    /// another board is not the agent that is meant.
    fn status_of(&self, agent: &str, board: &Path) -> AgentStatus {
        let answer = match ask(hc(&["get", agent, "--json"]), TIMEOUT) {
            Ok(answer) => answer,
            Err(failure) => return unreachable(failure.because),
        };
        if let Some(refusal) = answer.refusal() {
            if refusal.is_not_found {
                return AgentStatus::NotStarted;
            }
            return unreachable(format!(
                "hc would not say how {agent} is doing: {}",
                refusal.because
            ));
        }
        let json = match &answer.json {
            Some(json) if !json["state"].is_null() => json,
            _ => {
                return unreachable(format!(
                    "hc came back saying nothing this understands about {agent}{}",
                    answer.message()
                ));
            }
        };
        let marked = json["labels"]["board"].as_str();
        if marked.is_none_or(|marked| Path::new(marked) != resolved(board)) {
            return AgentStatus::NotStarted;
        }
        read_state(json)
    }

    /// Write a message to an agent that waits for one.
    fn send_text(&self, agent: &str, text: &str) -> Result<()> {
        let answer = ask(hc(&["send", "--json", agent, "--", text]), SEND_TIMEOUT)?;
        if let Some(refusal) = answer.refusal() {
            return fail(refusal.because);
        }
        if !answer.is_success {
            return fail(answer.unexplained());
        }
        Ok(())
    }

    /// Only a terminal of this board is closed: that cannot be undone, and another board
    /// may have one of the same name. The program may go on after that: it does where it
    /// runs in a container.
    fn stop(&self, agent: &str, board: &Path) -> Result<()> {
        let is_open = match self.status_of(agent, board) {
            AgentStatus::NotStarted
            | AgentStatus::Exited { .. }
            | AgentStatus::Unreachable { .. } => false,
            AgentStatus::Starting
            | AgentStatus::Working { .. }
            | AgentStatus::Idle { .. }
            | AgentStatus::Blocked { .. }
            | AgentStatus::Faulted { .. }
            | AgentStatus::Unreported { .. }
            | AgentStatus::Untracked { .. } => true,
        };
        if is_open {
            // Whether the agent has ended is seen by its program afterwards.
            let _ = run_in_own_group(hc(&["kill", "--json", agent]), TIMEOUT);
        }
        running_agents::end(board, agent)
    }
}

fn is_on_path(program: &str) -> bool {
    let is_program = |folder: PathBuf| {
        let details = fs::metadata(folder.join(program));
        details.is_ok_and(|metadata| {
            metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
        })
    };
    env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(is_program)
}

fn resolved(board: &Path) -> PathBuf {
    board.canonicalize().unwrap_or(board.to_path_buf())
}

fn hc(arguments: &[&str]) -> Command {
    let mut command = Command::new("hc");
    command.args(arguments);
    command
}

/// What `hc` answered to one command.
struct HcAnswer {
    is_success: bool,
    /// The code it ended with, or `None` if a signal ended it.
    code: Option<i32>,
    printed: String,
    errors: String,
    /// The last line of what it printed, if that is JSON.
    json: Option<Value>,
}

impl HcAnswer {
    fn refusal(&self) -> Option<HcRefusal> {
        self.json.as_ref().and_then(HcRefusal::read)
    }

    /// Return its own words, as the end of a sentence.
    fn message(&self) -> String {
        let errors = self.errors.trim();
        let message = if errors.is_empty() { self.printed.trim() } else { errors };
        if message.is_empty() { ".".to_string() } else { format!(": {message}") }
    }

    /// Say that it failed without a refusal.
    fn unexplained(&self) -> String {
        let code = self.code.map_or("a signal".to_string(), |code| code.to_string());
        format!("hc came back with {code} and did not say why{}", self.message())
    }
}

/// Run a command of `hc` and return its answer, or why there is none.
fn ask(command: Command, timeout: Duration) -> Result<HcAnswer> {
    let output = match run_in_own_group(command, timeout) {
        Ok(Some(output)) => output,
        Ok(None) => {
            let seconds = timeout.as_secs();
            return fail(format!("hc did not answer within {seconds} seconds."));
        }
        Err(error) => {
            return fail(format!(
                "could not run 'hc': {error}. Agents run in it, and it has to be on PATH."
            ));
        }
    };
    let printed = String::from_utf8_lossy(&output.stdout).into_owned();
    let errors = String::from_utf8_lossy(&output.stderr).into_owned();
    let json = last_json(&printed).or_else(|| last_json(&errors));
    let (is_success, code) = (output.status.success(), output.status.code());
    Ok(HcAnswer { is_success, code, printed, errors, json })
}

/// Why `hc` did not do what it was asked.
struct HcRefusal {
    because: String,
    is_not_found: bool,
}

impl HcRefusal {
    /// Return the refusal in an answer, or `None` if it is another answer.
    fn read(answer: &Value) -> Option<HcRefusal> {
        let error = answer["error"].as_object()?;
        let text = |name| error.get(name).and_then(Value::as_str);
        let message = text("message").unwrap_or("it refused and said nothing");
        let hint = text("hint").filter(|hint| !hint.is_empty());
        let hint = hint.map(|hint| format!(". {hint}")).unwrap_or_default();
        Some(HcRefusal {
            because: format!("{message}{hint}"),
            is_not_found: text("kind") == Some("not_found"),
        })
    }
}

fn unreachable(because: String) -> AgentStatus {
    AgentStatus::Unreachable { because }
}

/// Return the state of a terminal that belongs to this board.
fn read_state(answer: &Value) -> AgentStatus {
    if answer["state"] != "live" {
        let reason = answer["reason"].as_str().filter(|reason| !reason.is_empty());
        let reason = reason.or(answer["state"].as_str()).unwrap_or("it ended");
        return AgentStatus::Exited {
            reason: reason.to_string(),
            code: answer["exit_code"].as_i64(),
        };
    }
    let turn = answer["turn"].as_u64().unwrap_or(0);
    let status = &answer["status"];
    match status["state"].as_str() {
        Some("idle") if turn == 0 && is_new(answer) => AgentStatus::Starting,
        Some("working") => AgentStatus::Working { turn },
        Some("idle" | "done") => AgentStatus::Idle { turn },
        Some("blocked") => {
            let reason = match status["kind"].as_str() {
                Some("permission") => Some(BlockReason::Permission),
                Some("question") => Some(BlockReason::Question),
                Some("auth") => Some(BlockReason::SignIn),
                _ => None,
            };
            AgentStatus::Blocked { turn, reason }
        }
        Some("error") => AgentStatus::Faulted { turn },
        None => AgentStatus::Unreported {
            because:
                "the program is running, but hc does not know its state. The agent \
                      has not reported yet, or it does not support status reports."
                    .to_string(),
        },
        Some(state) => unreachable(format!(
            "hc reports the unknown agent state '{state}'. Known: working, idle, done, \
             blocked and error."
        )),
    }
}

/// Return whether the program may still be coming up.
fn is_new(answer: &Value) -> bool {
    let Some(created) = answer["created_ms"].as_u64() else {
        return false;
    };
    let created = UNIX_EPOCH + Duration::from_millis(created);
    // A moment that is still to come is one of a clock that is a little ahead.
    SystemTime::now().duration_since(created).map_or(true, |age| age < START_TIME)
}

/// Return the last line of a text as JSON.
fn last_json(text: &str) -> Option<Value> {
    serde_json::from_str(text.trim().lines().last()?).ok()
}
