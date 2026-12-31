//! Record which conversation an agent is in, when its program reports it.
//!
//! After `/clear` an agent has forgotten its role and task, and after its conversation
//! was shortened it has a summary that leaves out most of the rules. Its program
//! reports both, and the answer of the hook gives the role and the task to it again.

use std::path::Path;

use cwk_adapters::hook_call::HookPayload;
use cwk_adapters::providers::adapter_of;
use cwk_adapters::store::{Store, write_in_folder};
use cwk_adapters::{prompts, room_file, running_agents};
use cwk_domain::conversation::{Conversation, Provider};
use cwk_domain::failure::{Result, fail};
use cwk_domain::names::TaskId;
use cwk_domain::prompt::render;
use cwk_domain::room::Room;
use cwk_domain::task::Task;
use cwk_operations::running;

use crate::ATTEMPTS;
use crate::agent_launcher::Instructions;

/// Writes what agents are given to read. It is made in the layer that knows how texts
/// look.
pub trait InstructionWriter {
    fn for_task(&self, id: &TaskId) -> Result<Instructions>;
    fn for_room(&self, room: &Room) -> Result<Instructions>;
}

/// Answers agent programs that report a conversation.
pub struct SessionHook<'a> {
    pub root: &'a Path,
    pub provider: Provider,
    pub writer: &'a dyn InstructionWriter,
}

/// What an agent works in.
enum Place {
    Task(Box<Task>),
    Room(Room),
}

impl Place {
    fn conversation(&self) -> Option<&Conversation> {
        match self {
            Place::Task(task) => task.conversation.as_ref(),
            Place::Room(room) => room.conversation.as_ref(),
        }
    }
}

impl SessionHook<'_> {
    /// Record the conversation, and return what the hook has to print.
    ///
    /// `rules` is the digest of what the agent was started with. That holds for its
    /// first conversation. A second one, as after `/clear`, begins with nothing, so the
    /// whole prompt is printed for it, and also for the same one after it was
    /// shortened. A subagent, or another program that the agent starts, has the same
    /// marks and gets no answer.
    pub fn answer(&self, agent: &str, payload: &str, rules: &str) -> Result<String> {
        let nothing = Ok(String::new());
        let adapter = adapter_of(self.provider);
        let Some(session) = adapter.session(&HookPayload::read(payload)) else {
            return fail(format!(
                "{} reported a new conversation without its name, so it was not \
                 recorded and cannot be resumed.",
                self.provider.as_text()
            ));
        };
        if session.is_of_subagent {
            return nothing;
        }
        let place = self.place_of(agent)?;
        let Some(before) = place.conversation() else {
            self.record(&place, &session.name, rules)?;
            return nothing;
        };
        if before.is_same(&session.name, self.provider) {
            let is_needed = session.is_shortened && !has_ended(&place);
            return if is_needed { self.reminder(agent, &place) } else { nothing };
        }
        if running_agents::is_caller_inside_another() {
            return nothing;
        }
        let instructions = self.saved_instructions(agent, &place)?;
        if adapter.fits(&instructions.directive) {
            self.record(&place, &session.name, &instructions.digest())?;
            return Ok(adapter.answer(&instructions.directive));
        }
        self.record(&place, &session.name, "")?;
        Ok(adapter.answer(&self.prompt_location(agent)?))
    }

    fn place_of(&self, agent: &str) -> Result<Place> {
        let room = room_file::read(self.root)?;
        if let Some(room) = room.filter(|room| room.id.to_string() == agent) {
            return Ok(Place::Room(room));
        }
        let board = Store::read(self.root)?.board;
        match board.tasks().find(|task| task.id.to_string() == agent) {
            Some(task) => Ok(Place::Task(Box::new(task.clone()))),
            None => fail(format!("there is no {agent} on this board.")),
        }
    }

    /// Return the prompt for an agent that goes on with a shortened conversation.
    fn reminder(&self, agent: &str, place: &Place) -> Result<String> {
        let directive = self.saved_instructions(agent, place)?.directive;
        let shortened = self.render(prompts::SHORTENED, &[])?;
        let values = [("UPDATE", &*shortened), ("DIRECTIVE", &*directive)];
        let mut text = self.render(prompts::UPDATE_AND_DIRECTIVE, &values)?;
        if !adapter_of(self.provider).fits(&text) {
            text = format!("{shortened}\n\n{}", self.prompt_location(agent)?);
        }
        Ok(adapter_of(self.provider).answer(&text))
    }

    /// Return the whole prompt, written down where the agent can read it again.
    fn saved_instructions(&self, agent: &str, place: &Place) -> Result<Instructions> {
        let instructions = match place {
            Place::Task(task) => self.writer.for_task(&task.id)?,
            Place::Room(room) => self.writer.for_room(room)?,
        };
        let path = prompts::directive_path(self.root, agent);
        write_in_folder(&path, &instructions.directive)?;
        Ok(instructions)
    }

    /// Return where the whole prompt is, for a hook that cannot carry it.
    fn prompt_location(&self, agent: &str) -> Result<String> {
        let path = prompts::directive_path(self.root, agent).display().to_string();
        self.render(prompts::REREAD, &[("PROMPT", &path)])
    }

    fn render(&self, name: &str, values: &[(&str, &str)]) -> Result<String> {
        render(name, &prompts::read(self.root)?, values)
    }

    fn record(&self, place: &Place, name: &str, rules: &str) -> Result<()> {
        let id = match place {
            Place::Task(task) => &task.id,
            Place::Room(room) => return self.record_in_room(room, name, rules),
        };
        for _ in 0..ATTEMPTS {
            let store = Store::read(self.root)?;
            let provider = self.provider;
            let change =
                running::record_conversation(id, name, provider, rules, &store.board)?;
            match store.save(&change) {
                Err(failure) if failure.is_from_changed_board() => {}
                saved => return saved,
            }
        }
        fail(format!(
            "the board kept changing, so the conversation on {id} was not recorded."
        ))
    }

    fn record_in_room(&self, room: &Room, name: &str, rules: &str) -> Result<()> {
        if room_file::read(self.root)?.as_ref() != Some(room) {
            return fail(format!(
                "{} changed meanwhile, so its conversation was not recorded.",
                room.id
            ));
        }
        let conversation = Conversation {
            name: name.to_string(),
            provider: self.provider,
            losses_at_start: 0,
            rules: rules.to_string(),
        };
        let room = Room { conversation: Some(conversation), ..room.clone() };
        room_file::save(self.root, &room)
    }
}

/// Return whether the work was handed over or closed, so that no reminder is needed.
fn has_ended(place: &Place) -> bool {
    matches!(place, Place::Task(task) if task.stage.is_terminal())
}
