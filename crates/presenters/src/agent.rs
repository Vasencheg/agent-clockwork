//! Which agent program each role gets, and how an agent does: on a task, and in the
//! room. Used by `cwk agent list` and by the line about the agent of a task.

use cwk_domain::agent_status::{AgentStatus, BlockReason};
use cwk_domain::conversation::Provider;
use cwk_domain::names::RoleName;
use cwk_domain::room::RoomStatus;
use cwk_domain::setup::Setup;

use crate::block::Block;
use crate::text::Text;
use crate::theme::{self, ACTIVE, QUIET, WAITS, WRONG, section, table};

/// Render the agent of each role, and the programs that no role gets. `programs` says
/// of each whether it is installed. The host is given by its name in the settings.
pub fn as_table(
    programs: &[(Provider, bool)],
    setups: &[(RoleName, Setup)],
    host: &str,
    has_host: bool,
) -> Block {
    let mut programs = programs.to_vec();
    programs.sort_by_key(|(provider, _)| provider.as_text());
    let mut rows = Vec::new();
    let mut unused = Vec::new();
    for (provider, is_installed) in programs {
        let name = match is_installed {
            true => Text::plain(provider.as_text()),
            false => {
                Text::styled(format!("{} (not installed)", provider.as_text()), WAITS)
            }
        };
        let its_own = setups.iter().filter(|(_, setup)| setup.provider == provider);
        let count = rows.len();
        for (role, setup) in its_own {
            let model = setup.model.as_ref().map(ToString::to_string);
            let effort = setup.effort.map(|effort| effort.as_text());
            rows.push(vec![
                Text::plain(role.to_string()),
                name.clone(),
                Text::plain(model.unwrap_or_default()),
                Text::plain(effort.unwrap_or_default()),
                match setup.is_from_settings {
                    true => Text::plain("settings"),
                    false => Text::styled("default", QUIET),
                },
            ]);
        }
        if rows.len() == count {
            unused.push(name.as_plain());
        }
    }
    let table = table(&["role", "agent", "model", "effort", "set by"], &[], rows);
    let mut parts = vec![section("Agents", Block::Table(table), "")];
    if !unused.is_empty() {
        let unused = format!("no role uses: {}", unused.join(", "));
        parts.push(Block::Text(theme::note(&unused)));
    }
    parts.push(Block::Text(match has_host {
        true => theme::quiet(&format!("They run in {host}.")),
        false => theme::warning(&format!(
            "Agents run in {host}, which is not installed here. Install it or choose \
             another host in settings; nothing starts until then."
        )),
    }));
    Block::Group(parts)
}

/// Return the note that a role has no agent of its own in the settings.
pub fn as_default(role: &RoleName, setup: &Setup) -> Text {
    theme::note(&format!(
        "{role} has no agent in settings, so it uses the default: {}.",
        setup.as_text()
    ))
}

/// Return the line about the agent on a task.
pub fn as_line(agent: &AgentStatus) -> Text {
    let (mark, style) = match agent {
        AgentStatus::Starting | AgentStatus::Working { .. } => ("⟳", ACTIVE),
        AgentStatus::Idle { .. } => ("⏸", WAITS),
        AgentStatus::Blocked { .. } => ("✋", WAITS),
        AgentStatus::Faulted { .. } | AgentStatus::Exited { .. } => ("✗", WRONG),
        AgentStatus::NotStarted
        | AgentStatus::Unreported { .. }
        | AgentStatus::Untracked { .. }
        | AgentStatus::Unreachable { .. } => ("·", QUIET),
    };
    Text::styled(format!("{mark} {}", describe(agent)), style)
}

/// Return how the agent on a task does.
pub fn describe(agent: &AgentStatus) -> String {
    match agent {
        AgentStatus::Starting => "its agent is starting.".to_string(),
        AgentStatus::Working { turn } => {
            format!("an agent is working on it{}.", turns(*turn))
        }
        AgentStatus::Idle { turn } => {
            format!("its agent is waiting for the next message{}.", turns(*turn))
        }
        AgentStatus::Blocked { turn, reason } => {
            let need = match reason {
                Some(BlockReason::Permission) => "permission to do something",
                Some(BlockReason::Question) => "an answer to a question",
                Some(BlockReason::SignIn) => "a sign-in",
                None => "something it did not name",
            };
            let turns = turns(*turn);
            format!("its agent stopped and is waiting for {need}{turns}.")
        }
        AgentStatus::Faulted { turn } => format!(
            "its agent stopped on an error{}. The terminal is still open and shows it.",
            turns(*turn)
        ),
        AgentStatus::Exited { reason, code: Some(code) } => {
            format!("its agent ended ({reason}, {code}).")
        }
        AgentStatus::Exited { reason, code: None } => {
            format!("its agent ended ({reason}).")
        }
        AgentStatus::NotStarted => "it has no agent.".to_string(),
        AgentStatus::Unreported { because }
        | AgentStatus::Untracked { because }
        | AgentStatus::Unreachable { because } => because.clone(),
    }
}

fn turns(turn: u64) -> String {
    match turn {
        0 => String::new(),
        1 => ", 1 turn done".to_string(),
        _ => format!(", {turn} turns done"),
    }
}

/// Return the line about the room. A running motor starts its agent when needed.
pub fn as_room_line(room: &RoomStatus, has_motor: bool) -> Text {
    let state = match &room.agent {
        AgentStatus::Starting => "is starting",
        AgentStatus::Working { .. } => "is working",
        AgentStatus::Idle { .. } => "is waiting for you or for news",
        AgentStatus::Blocked { .. } => "is at a dialog that only you can answer",
        AgentStatus::Faulted { .. } => "stopped on an error",
        AgentStatus::Unreported { .. } | AgentStatus::Untracked { .. } => {
            "has not reported its state yet"
        }
        AgentStatus::Exited { .. } | AgentStatus::NotStarted if has_motor => {
            "is away, and is started when a decision is needed"
        }
        AgentStatus::Exited { .. } | AgentStatus::NotStarted => "is away",
        AgentStatus::Unreachable { because } => {
            &format!("has an unknown state: {because}")
        }
    };
    Text::styled("⌂ ", ACTIVE)
        .and(Text::plain(format!("the room: {} {state}: ", room.role)))
        .and(Text::styled("cwk room", ACTIVE))
}
