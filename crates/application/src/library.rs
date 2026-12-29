//! What agents are given to read: prompts, documents, notes, and the roles that say who
//! gets what. A board may put its own prompts and roles in the place of those of the
//! engine, and add documents to them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::bookkeeping;

use cwk_adapters::knowledge::Topics;
use cwk_adapters::roles::SourcedRoles;
use cwk_adapters::settings_overview::SettingsOverview;
use cwk_adapters::{
    assets, documents, knowledge, prompts, roles, skills, version, worktrees,
};
use cwk_domain::actor::Actor;
use cwk_domain::document::DocumentMap;
use cwk_domain::event::Event;
use cwk_domain::failure::{Failure, Remedy, Result, fail};
use cwk_domain::names::{DocumentName, RoleName, TopicName};
use cwk_domain::note::Note;
use cwk_domain::prompt;
use cwk_domain::role::{Role, RoleCheck, RoleMap};

/// The texts that count on one board.
pub struct Library<'a> {
    pub root: &'a Path,
}

/// A prompt, and the file with the template it was made from.
pub struct Prompt {
    pub text: String,
    pub source: PathBuf,
}

/// What notes there are, for the one who asked.
pub enum NoteList {
    OfRole(RoleName, Topics),
    /// Of every role that has notes, for a person who named none.
    OfAllRoles(BTreeMap<RoleName, Vec<TopicName>>),
}

/// A note that was written.
pub struct WrittenNote {
    /// The role that has it now.
    pub role: RoleName,
    /// Whether it replaced an earlier one about the same topic.
    pub is_corrected: bool,
}

impl Library<'_> {
    /// Return all roles.
    pub fn roles(&self) -> Result<RoleMap> {
        roles::read(self.root)
    }

    /// Return all roles, and where each comes from.
    pub fn roles_with_sources(&self) -> Result<SourcedRoles> {
        roles::read_with_sources(self.root)
    }

    /// Return one role.
    pub fn role(&self, name: &RoleName) -> Result<Role> {
        let mut roles = roles::read(self.root)?;
        roles.remove(name).ok_or_else(|| {
            let names: Vec<String> = roles.keys().map(ToString::to_string).collect();
            Failure::new(format!(
                "there is no role {name} on this board. It has: {}.",
                names.join(", ")
            ))
        })
    }

    /// Say what is wrong with the files of these roles.
    pub fn check_roles<'r>(
        &self,
        roles: impl IntoIterator<Item = &'r Role>,
    ) -> Result<Vec<RoleCheck>> {
        documents::check_names(self.root)?;
        let project = worktrees::project_of(self.root)?;
        let skills = skills::available(&project.folder)?;
        let documents: BTreeSet<DocumentName> = self.documents()?.into_keys().collect();
        let templates = prompts::read(self.root)?;
        let checks =
            roles.into_iter().map(|role| role.check(&skills, &documents, &templates));
        Ok(checks.collect())
    }

    /// Refuse a role that cannot work, and return what else is doubtful about it.
    pub fn check_role(&self, role: &Role) -> Result<Vec<String>> {
        let mut warnings = Vec::new();
        for check in self.check_roles([role])? {
            check.check_usable()?;
            warnings.extend(check.warnings);
        }
        Ok(warnings)
    }

    /// Refuse a role that cannot work, or that this board does not have.
    pub fn check_role_named(&self, name: &RoleName) -> Result<()> {
        match self.roles()?.get(name) {
            Some(role) => self.check_role(role).map(drop),
            None => fail(format!("there is no role {name} on this board.")),
        }
    }

    /// Return why agents cannot work in these roles, for those where they cannot.
    pub fn faults_of<'r>(
        &self,
        names: impl IntoIterator<Item = &'r RoleName>,
    ) -> BTreeMap<RoleName, Failure> {
        let faults = names.into_iter().filter_map(|name| {
            self.check_role_named(name).err().map(|fault| (name.clone(), fault))
        });
        faults.collect()
    }

    /// Return what a role has notes about.
    pub fn topics_of(&self, role: &RoleName) -> Result<Topics> {
        knowledge::topics_of(self.root, role)
    }

    /// Return what notes there are of the role that is named, or else of the role that
    /// acts.
    pub fn note_list(
        &self,
        actor: &Actor,
        named: Option<RoleName>,
    ) -> Result<NoteList> {
        Ok(match self.owner_of_notes(actor, named)? {
            Some(role) => {
                let topics = self.topics_of(&role)?;
                NoteList::OfRole(role, topics)
            }
            None => NoteList::OfAllRoles(knowledge::all_topics(self.root)?),
        })
    }

    /// Return whose notes are meant, or `None` for a person who named no role. Refuse
    /// an agent that names another role than its own and does not plan.
    fn owner_of_notes(
        &self,
        actor: &Actor,
        named: Option<RoleName>,
    ) -> Result<Option<RoleName>> {
        let own = match actor {
            Actor::Agent(role) => Some(role.clone()),
            Actor::Person(_) => None,
        };
        if named.is_some() && named != own {
            actor.check_may_plan(&self.roles()?)?;
        }
        Ok(named.or(own))
    }

    /// Return the documents that roles of this board can be given.
    pub fn documents(&self) -> Result<DocumentMap> {
        documents::read(self.root)
    }

    /// Return the prompt of a role with these values.
    pub fn role_prompt(&self, role: &Role, values: &[(&str, &str)]) -> Result<Prompt> {
        let name = role.prompt.as_ref().map(ToString::to_string);
        self.prompt(name.as_deref().unwrap_or(prompts::ROLE), values)
    }

    /// Return the whole prompt for an agent on a task with these values.
    pub fn task_prompt(&self, values: &[(&str, &str)]) -> Result<Prompt> {
        self.prompt(prompts::DIRECTIVE, values)
    }

    /// Return all that the agent in the room reads first, with these values.
    pub fn room_prompt(&self, values: &[(&str, &str)]) -> Result<Prompt> {
        self.prompt(prompts::ROOM, values)
    }

    fn prompt(&self, name: &str, values: &[(&str, &str)]) -> Result<Prompt> {
        let templates = prompts::read(self.root)?;
        Ok(Prompt {
            text: prompt::render(name, &templates, values)?,
            source: prompts::source_of(self.root, name)?,
        })
    }

    /// Return the note of the role that is named, or else of the role that acts. A
    /// person need not name one.
    pub fn note_for(
        &self,
        actor: &Actor,
        named: Option<RoleName>,
        topic: &TopicName,
    ) -> Result<Note> {
        if let Some(role) = self.owner_of_notes(actor, named)? {
            let note = knowledge::read(self.root, &role, topic)?;
            return note.map_or_else(|| self.no_note(&role, topic), Ok);
        }
        let mut notes = Vec::new();
        for role in knowledge::all_topics(self.root)?.keys() {
            notes.extend(knowledge::read(self.root, role, topic)?);
        }
        if notes.len() > 1 {
            let roles: Vec<String> =
                notes.iter().map(|note| note.role.to_string()).collect();
            let because =
                format!("{} each have a note about {topic}.", roles.join(", "));
            return Err(Failure::new(because).with(Remedy::NameRole));
        }
        notes.pop().ok_or_else(|| {
            Failure::new(format!("no role has a note about {topic}."))
                .with(Remedy::ListNotes)
        })
    }

    fn no_note(&self, role: &RoleName, topic: &TopicName) -> Result<Note> {
        let topics = knowledge::topics_of(self.root, role)?.topics;
        let topics: Vec<String> = topics.iter().map(ToString::to_string).collect();
        let topics =
            if topics.is_empty() { "nothing".to_string() } else { topics.join(", ") };
        fail(format!("{role} has no note about {topic}. It has: {topics}."))
    }

    /// Write a note for the role that is named, or else for the role that acts.
    pub fn write_note(
        &self,
        actor: &Actor,
        named: Option<RoleName>,
        topic: TopicName,
        text: &str,
    ) -> Result<WrittenNote> {
        // No agent would read a note of a role that does not exist.
        if let Some(role) = &named {
            self.role(role)?;
        }
        let Some(role) = self.owner_of_notes(actor, named)? else {
            let because = "no role is named, and a note belongs to one.";
            return Err(Failure::new(because).with(Remedy::NameRole));
        };
        let note = Note::new(role, topic, text)?;
        let is_corrected = knowledge::write(self.root, &note)?;
        let event = Event::NoteWritten {
            role: note.role.clone(),
            topic: note.topic,
            author: actor.clone(),
            is_corrected,
        };
        bookkeeping::write_down(self.root, &[event], None)?;
        Ok(WrittenNote { role: note.role, is_corrected })
    }
}

/// Write the files of the engine to the folder where agents open them. Return the
/// folder if any was written.
pub fn unpack() -> Result<Option<PathBuf>> {
    if assets::unpack()? { assets::folder().map(Some) } else { Ok(None) }
}

/// Return the number of the version, and the commit it was built from if that is known.
/// The last one says whether files were changed since that commit.
pub fn version() -> (&'static str, Option<(String, bool)>) {
    let built_from: BTreeMap<String, String> =
        version::built_from().into_iter().collect();
    let is_changed = built_from.get("changed").is_some_and(|answer| answer == "yes");
    let commit = built_from.get("commit").map(|commit| (commit.clone(), is_changed));
    (version::NUMBER, commit)
}

/// Return the settings that count on a board, and where each was set.
pub fn settings(root: &Path) -> Result<SettingsOverview> {
    SettingsOverview::read(root)
}

/// Return the text that shows every setting there is.
pub fn settings_example() -> Result<&'static str> {
    assets::settings_example()
}
