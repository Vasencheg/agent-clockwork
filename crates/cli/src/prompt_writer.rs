//! Write the texts for agents, and the notices for the person.
//!
//! A prompt is a template of the board, filled with what the presenters say about the
//! role and the task.

use std::path::Path;

use cwk_application::agent_launcher::Instructions;
use cwk_application::library::{Library, Prompt};
use cwk_application::notifier::MessageWriter;
use cwk_application::prompt_sources::{RoomSources, TaskSources};
use cwk_application::session_hook::InstructionWriter;
use cwk_domain::call::Call;
use cwk_domain::failure::{Failure, Result};
use cwk_domain::motor::MotorFault;
use cwk_domain::names::{RoleName, TaskId};
use cwk_domain::proposal::Proposal;
use cwk_domain::role::Role;
use cwk_domain::room::Room;
use cwk_presenters::{calls, proposals as proposal_view, resources as resource_view};
use cwk_presenters::{role, task};

/// The values for a template, by the names of their marks.
type Values = Vec<(&'static str, String)>;

/// Writes the prompts for the agents on one board.
pub struct PromptWriter<'a> {
    pub root: &'a Path,
}

impl InstructionWriter for PromptWriter<'_> {
    fn for_task(&self, id: &TaskId) -> Result<Instructions> {
        let sources = TaskSources::read(self.root, id)?;
        let directive = self.task_prompt(&sources)?.text;
        let of_task =
            task::prompt_values(&sources.task, &sources.board, &sources.resources);
        let values = self.values_for_rules(&sources.role, of_task)?;
        let rules = self.library().task_prompt(&borrowed(&values))?.text;
        Ok(Instructions { directive, rules })
    }

    fn for_room(&self, room: &Room) -> Result<Instructions> {
        let RoomSources { role, resources } = RoomSources::read(self.root, room)?;
        let used = resource_view::as_prompt_text(&[], &resources);
        let of_room = vec![("RESOURCES", used)];
        let rules = self.values_for_rules(&role, of_room.clone())?;
        let values = [self.role_values(&role)?, of_room].concat();
        Ok(Instructions {
            directive: self.library().room_prompt(&borrowed(&values))?.text,
            rules: self.library().room_prompt(&borrowed(&rules))?.text,
        })
    }
}

impl MessageWriter for PromptWriter<'_> {
    fn notice(&self, call: &Call, role: Option<&RoleName>) -> String {
        calls::as_notice(call, role)
    }

    fn message(&self, call: &Call) -> String {
        calls::as_message(call)
    }

    fn undecided(&self, proposals: &[Proposal]) -> String {
        proposal_view::as_prompt_text(proposals)
    }

    fn motor_fault(
        &self,
        fault: MotorFault,
        failure: &Failure,
        log: Option<&Path>,
    ) -> String {
        calls::as_motor_fault(fault, failure, log)
    }
}

impl PromptWriter<'_> {
    fn library(&self) -> Library<'_> {
        Library { root: self.root }
    }

    /// Return the prompt of a role by itself, as `cwk role prompt` shows it.
    pub fn role_prompt(&self, role: &Role) -> Result<Prompt> {
        let values = self.role_values(role)?;
        self.library().role_prompt(role, &borrowed(&values))
    }

    /// Return all that an agent reads that is started on a task.
    pub fn task_prompt(&self, sources: &TaskSources) -> Result<Prompt> {
        let mut values = self.role_values(&sources.role)?;
        values.extend(task::prompt_values(
            &sources.task,
            &sources.board,
            &sources.resources,
        ));
        self.library().task_prompt(&borrowed(&values))
    }

    /// Return the values without what differs from one start to the next: those
    /// `of_work`, and what the role has notes about.
    fn values_for_rules(&self, role: &Role, of_work: Values) -> Result<Values> {
        let mut values = self.role_values(role)?;
        for (_, value) in values.iter_mut().filter(|(name, _)| *name == "KNOWLEDGE") {
            value.clear();
        }
        for (name, _) in of_work {
            if values.iter().all(|(known, _)| *known != name) {
                values.push((name, String::new()));
            }
        }
        Ok(values)
    }

    fn role_values(&self, role: &Role) -> Result<Values> {
        let library = self.library();
        let topics = library.topics_of(&role.name)?.topics;
        Ok(role::prompt_values(role, &library.documents()?, &topics))
    }
}

fn borrowed(values: &Values) -> Vec<(&str, &str)> {
    values.iter().map(|(name, value)| (*name, value.as_str())).collect()
}
