//! Open the planning room, and put an agent in it.
//!
//! The room is the terminal where the person and a planner talk, apart from any task.
//! It goes on in its last conversation, unless a new one is asked for or the role
//! changed.

use std::path::Path;

use cwk_adapters::host::{self, Host};
use cwk_adapters::launcher::{self, AgentStart};
use cwk_adapters::role_setups::RoleSetups;
use cwk_adapters::settings::Settings;
use cwk_adapters::{delivery_log, prompts, random, roles, room_file, worktrees};
use cwk_domain::actor::Actor;
use cwk_domain::agent_status::AgentStatus;
use cwk_domain::event::Event;
use cwk_domain::failure::{Result, fail};
use cwk_domain::names::{RoleName, RoomId};
use cwk_domain::prompt::render;
use cwk_domain::room::Room;
use cwk_operations::room as room_operation;

use crate::bookkeeping;
use crate::conversation_choice::choose_conversation;
use crate::library::Library;
use crate::orphaned_agents;
use crate::session_hook::InstructionWriter;

/// Keeps the room of one board.
pub struct RoomKeeper<'a> {
    pub root: &'a Path,
    pub writer: &'a dyn InstructionWriter,
}

/// The room, open and with an agent in it.
pub struct OpenRoom {
    pub role: RoleName,
    /// The command that opens its terminal.
    pub attach_command: Vec<String>,
}

impl RoomKeeper<'_> {
    /// Open the room, and start its agent if none is there. An agent that is there is
    /// ended only if `is_fresh`, or if the room goes to another role.
    pub fn enter(
        &self,
        actor: &Actor,
        role: Option<&RoleName>,
        is_fresh: bool,
    ) -> Result<OpenRoom> {
        let host = Settings::read(self.root)?.host;
        if !host.has_terminal() {
            let others = host::ALL.into_iter().filter(|other| other.has_terminal());
            let others: Vec<&str> = others.map(Host::as_text).collect();
            return fail(format!(
                "{} has no terminal, and the room needs one. Choose another under \
                 [host] in settings: {}.",
                host.as_text(),
                others.join(", ")
            ));
        }
        let earlier = room_file::read(self.root)?;
        let earlier_role = earlier.as_ref().map(|room| room.role.clone());
        let roles = roles::read(self.root)?;
        let id = RoomId::new(&random::room_name()?)?;
        let mut room =
            room_operation::open(earlier, actor, role, is_fresh, &roles, id)?;
        let is_fresh = is_fresh || earlier_role.is_some_and(|role| role != room.role);
        let _lock = delivery_log::lock_deliveries(self.root)?;
        // Read again: a motor may have started the agent while this waited.
        if !is_fresh && let Some(current) = room_file::read(self.root)? {
            room = current;
        }
        self.ensure_agent(host, &room, is_fresh)?;
        let agent = room.id.to_string();
        let attach_command = host.attach_command(&agent).unwrap_or_default();
        Ok(OpenRoom { role: room.role, attach_command })
    }

    /// Leave the agent that is there, or start one.
    fn ensure_agent(
        &self,
        host: &'static dyn Host,
        room: &Room,
        is_fresh: bool,
    ) -> Result<()> {
        let agent = room.id.to_string();
        match host.status_of(&agent, self.root) {
            AgentStatus::Unreachable { because } => return fail(because),
            AgentStatus::Exited { .. }
            | AgentStatus::NotStarted
            | AgentStatus::Untracked { .. } => {}
            _ if !is_fresh => return Ok(()),
            AgentStatus::Starting | AgentStatus::Working { .. } => {
                return fail(
                    "the agent in the room is busy. A new conversation begins when it \
                     has finished, or was stopped in the terminal.",
                );
            }
            // If it goes on, the start finds it.
            _ => drop(host.stop(&agent, self.root)),
        }
        let templates = prompts::read(self.root)?;
        let message = templates.get(prompts::PERSON_ENTERED).cloned();
        let message = message.unwrap_or_default();
        self.launch(host, room, &message, "the person came in")
    }

    /// Tell the agent in the room something, or start one with it. `status` is how the
    /// agent does, as the caller has just asked.
    pub fn send_text(
        &self,
        host: &'static dyn Host,
        room: &Room,
        status: &AgentStatus,
        text: &str,
        because: &str,
    ) -> Result<()> {
        match status {
            AgentStatus::Idle { .. } => {
                let agent = room.id.to_string();
                let path = prompts::directive_path(self.root, &agent);
                let path = path.display().to_string();
                let templates = prompts::read(self.root)?;
                let reread =
                    render(prompts::REREAD, &templates, &[("PROMPT", &*path)])?;
                host.send_text(&agent, &format!("{text}\n\n{reread}"))
            }
            AgentStatus::Exited { .. } | AgentStatus::NotStarted => {
                self.launch(host, room, text, because)
            }
            AgentStatus::Unreported { because }
            | AgentStatus::Untracked { because }
            | AgentStatus::Unreachable { because } => {
                fail(format!("the planner in the room cannot be told: {because}"))
            }
            AgentStatus::Starting
            | AgentStatus::Working { .. }
            | AgentStatus::Blocked { .. }
            | AgentStatus::Faulted { .. } => {
                fail("the planner is in the room and cannot be told there.")
            }
        }
    }

    /// Start the agent of the room with a message. `because` says who or what needs it.
    ///
    /// The conversation is written down before the start, because a hook of the agent
    /// can write it too. After a failed start the room is as before, unless a hook has
    /// changed it.
    fn launch(
        &self,
        host: &'static dyn Host,
        room: &Room,
        message: &str,
        because: &str,
    ) -> Result<()> {
        room_operation::check_role(room, &roles::read(self.root)?)?;
        Library { root: self.root }.check_role_named(&room.role)?;
        let agent = room.id.to_string();
        orphaned_agents::end(self.root, host, &agent)?;
        let setups = RoleSetups::read(self.root)?;
        let setup = setups.of(&room.role);
        let instructions = self.writer.for_room(room)?;
        let rules = instructions.digest();
        let earlier = room.conversation.as_ref();
        let (session, conversation) =
            choose_conversation(earlier, setup.provider, 0, &rules)?;
        let is_resumed = session.as_ref().is_some_and(|session| session.is_resumed);
        let (message, directive) = if is_resumed {
            let update = self.update_text(&agent, message)?;
            let directive = instructions.directive;
            let knows_rules = earlier.is_some_and(|earlier| earlier.rules == rules);
            let message = if knows_rules {
                update
            } else {
                self.with_directive(&update, &directive)?
            };
            (message, directive)
        } else {
            let whole = format!("{}\n\n{message}", instructions.directive);
            (whole.clone(), whole)
        };
        let before = room_file::read(self.root)?;
        let updated = Room { conversation, ..room.clone() };
        room_file::save(self.root, &updated)?;
        let started = launcher::start(
            host,
            &AgentStart {
                root: self.root,
                agent: &agent,
                is_in_room: true,
                role: &room.role,
                setup,
                session: session.as_ref(),
                folder: &worktrees::project_of(self.root)?.folder,
                message: &message,
                directive: &directive,
                rules: &rules,
            },
        );
        if started.is_err() && room_file::read(self.root)?.as_ref() == Some(&updated) {
            match &before {
                Some(before) => room_file::save(self.root, before)?,
                None => room_file::remove(self.root)?,
            }
        }
        started?;
        let entered = Event::RoomEntered {
            role: room.role.clone(),
            is_resumed,
            because: because.to_string(),
        };
        bookkeeping::write_down(self.root, &[entered], None)
    }

    /// Return what an agent is told that goes on in its conversation.
    fn update_text(&self, agent: &str, message: &str) -> Result<String> {
        let path = prompts::directive_path(self.root, agent).display().to_string();
        let values = [("NOW", message), ("PROMPT", &*path)];
        render(prompts::ROOM_RESUMED, &prompts::read(self.root)?, &values)
    }

    /// Return the update with the whole prompt after it, for rules that have changed.
    fn with_directive(&self, update: &str, directive: &str) -> Result<String> {
        let values = [("UPDATE", update), ("DIRECTIVE", directive)];
        render(prompts::UPDATE_AND_DIRECTIVE, &prompts::read(self.root)?, &values)
    }
}
