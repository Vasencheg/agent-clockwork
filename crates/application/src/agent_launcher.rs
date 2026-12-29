//! Put an agent on a task, and record it.
//!
//! The agent starts first, and the task is saved as in progress after it. So a start
//! that failed leaves no task without an agent.

use std::path::{Path, PathBuf};

use cwk_adapters::journal::Journal;
use cwk_adapters::launcher::{self, AgentStart};
use cwk_adapters::role_setups::RoleSetups;
use cwk_adapters::settings::Settings;
use cwk_adapters::store::Store;
use cwk_adapters::{prompts, skills, version};
use cwk_domain::change::Change;
use cwk_domain::conversation::Conversation;
use cwk_domain::digest::digest_of;
use cwk_domain::event::Event;
use cwk_domain::failure::{Failure, Result};
use cwk_domain::prompt;
use cwk_domain::role::RoleMap;
use cwk_domain::setup::Setup;
use cwk_domain::task::Task;

use crate::ATTEMPTS;
use crate::agent_updates::news_text;
use crate::bookkeeping;
use crate::conversation_choice::choose_conversation;
use crate::folder_allocator::FolderAllocator;
use crate::library::Library;
use crate::orphaned_agents;

/// What an agent is given to read when it is started.
pub struct Instructions {
    /// The whole prompt.
    pub directive: String,
    /// The prompt without what differs from one start to the next. Another text means
    /// that the role or the rules have changed.
    pub rules: String,
}

impl Instructions {
    /// Return a short digest of the rules.
    pub fn digest(&self) -> String {
        digest_of(&self.rules).chars().take(12).collect()
    }
}

/// Starts agents on the tasks of one board, or tells those that are there already.
pub struct AgentLauncher<'a> {
    pub root: &'a Path,
    pub settings: &'a Settings,
    pub setups: &'a RoleSetups,
    pub roles: &'a RoleMap,
}

/// How an agent came to its task.
enum Arrival {
    /// It was started, in this conversation if the name is known already.
    Started(Option<Conversation>),
    /// It was there and has been told.
    Told,
}

/// Why a start failed, and whether an agent is on the task all the same: then only what
/// comes after the start went wrong.
pub struct FailedLaunch {
    pub failure: Failure,
    pub is_agent_at_work: bool,
}

impl From<Failure> for FailedLaunch {
    fn from(failure: Failure) -> FailedLaunch {
        FailedLaunch { failure, is_agent_at_work: false }
    }
}

/// The change that was saved with a start, or why there was no start.
pub type LaunchResult = std::result::Result<Change, FailedLaunch>;

/// Return a fault that came after the start was saved.
fn failed_after_start(failure: Failure) -> FailedLaunch {
    FailedLaunch { failure, is_agent_at_work: true }
}

impl AgentLauncher<'_> {
    /// Make sure that an agent is on the task, then save what was decided. `decide`
    /// reads the board and says whether the task may start. It is asked again if the
    /// board changed while the agent started. `update` is what the agent has to hear
    /// even in a new conversation.
    pub fn launch(
        &self,
        task: &Task,
        decided: (Store, Change),
        folders: &FolderAllocator,
        instructions: &Instructions,
        update: Option<&str>,
        decide: impl Fn() -> Result<(Store, Change)>,
    ) -> LaunchResult {
        Library { root: self.root }.check_role_named(&task.role)?;
        let setup = self.setups.of(&task.role);
        orphaned_agents::end(self.root, self.settings.host, &task.id.to_string())?;
        let (folder, new_files) = self.prepare_folder(task, folders)?;
        let arrival = self.bring_agent(task, setup, &folder, instructions, update)?;
        let mut change = self.save(task, decided, &arrival, decide)?;
        let event = match arrival {
            Arrival::Started(_) => self.started_event(task, setup),
            Arrival::Told => {
                Event::AgentCarriedOn { task: task.id.clone(), role: task.role.clone() }
            }
        };
        let mut events = vec![event];
        if !new_files.is_empty() {
            let taken =
                Event::NewFilesTaken { task: task.id.clone(), files: new_files };
            change.events.push(taken.clone());
            events.push(taken);
        }
        bookkeeping::write_down(self.root, &events, None)
            .map_err(failed_after_start)?;
        Ok(change)
    }

    /// Return the folder to work in, and the new files that came along to the branch.
    fn prepare_folder(
        &self,
        task: &Task,
        folders: &FolderAllocator,
    ) -> Result<(PathBuf, Vec<String>)> {
        if !folders.board.is_leaf(&task.id) {
            return Ok((folders.folder_of_planner(task)?.folder, Vec::new()));
        }
        let (checkout, new_files) = folders.prepare(task).map_err(|failure| {
            failure.after(&format!("{} was not started", task.id))
        })?;
        Ok((checkout.folder, new_files))
    }

    /// Tell the agent that is there already, or start one.
    fn bring_agent(
        &self,
        task: &Task,
        setup: &Setup,
        folder: &Path,
        instructions: &Instructions,
        update: Option<&str>,
    ) -> Result<Arrival> {
        let agent = task.id.to_string();
        let provider = setup.provider;
        let is_always_told = update.is_some();
        let update = match update {
            Some(update) => update.to_string(),
            None => {
                let journal = Journal::read(self.root)?;
                let news = journal.untold_news(&task.id, Some(&agent));
                news_text(self.root, task, &agent, &news)?
            }
        };
        let earlier = task.conversation.as_ref();
        let has_other_program =
            earlier.is_some_and(|conversation| conversation.provider != provider);
        let host = self.settings.host;
        launcher::check_host(host)?;
        if launcher::tell_running(host, self.root, &agent, &update, has_other_program)?
        {
            return Ok(Arrival::Told);
        }
        let rules = instructions.digest();
        let (session, conversation) =
            choose_conversation(earlier, provider, task.agents_lost, &rules)?;
        let is_resumed = session.as_ref().is_some_and(|session| session.is_resumed);
        let knows_rules =
            earlier.is_some_and(|conversation| conversation.rules == rules);
        let message = if is_resumed && knows_rules {
            update
        } else if is_resumed || is_always_told {
            let values =
                [("UPDATE", &*update), ("DIRECTIVE", &*instructions.directive)];
            let templates = prompts::read(self.root)?;
            prompt::render(prompts::UPDATE_AND_DIRECTIVE, &templates, &values)?
        } else {
            instructions.directive.clone()
        };
        launcher::start(
            host,
            &AgentStart {
                root: self.root,
                agent: &agent,
                is_in_room: false,
                role: &task.role,
                setup,
                session: session.as_ref(),
                folder,
                message: &message,
                directive: &instructions.directive,
                rules: &rules,
            },
        )?;
        Ok(Arrival::Started(conversation))
    }

    /// Save a start whose agent runs already. If the board changed meanwhile, it is
    /// decided again. An agent that was started for it is ended if it may not be on the
    /// task any more, so that none works unknown. One that was there before goes on.
    fn save(
        &self,
        task: &Task,
        decided: (Store, Change),
        arrival: &Arrival,
        decide: impl Fn() -> Result<(Store, Change)>,
    ) -> LaunchResult {
        let stop = |failure: Failure| {
            if matches!(arrival, Arrival::Told) {
                let because = format!(
                    "{} Its agent was told already, and goes on.",
                    failure.because
                );
                return failed_after_start(Failure { because, ..failure });
            }
            let ended = self.settings.host.stop(&task.id.to_string(), self.root);
            let outcome = match &ended {
                Ok(()) => "Its agent was ended.".to_string(),
                Err(because) => format!("Its agent was not ended: {because}"),
            };
            let because = format!("{} {outcome}", failure.because);
            FailedLaunch {
                failure: Failure { because, ..failure },
                is_agent_at_work: ended.is_err(),
            }
        };
        let (mut store, mut change) = decided;
        for _ in 0..ATTEMPTS {
            for started in change.tasks.iter_mut().filter(|other| other.id == task.id) {
                record_agent(started, arrival, task.conversation.as_ref());
            }
            match store.save(&change) {
                Ok(()) => {
                    bookkeeping::write_down(self.root, &change.events, None)
                        .map_err(failed_after_start)?;
                    return Ok(change);
                }
                Err(failure) if failure.is_from_changed_board() => {}
                Err(failure) => return Err(stop(failure)),
            }
            (store, change) = decide().map_err(stop)?;
        }
        let because = format!("{} was not started: the board kept changing.", task.id);
        Err(stop(Failure::new(because)))
    }

    fn started_event(&self, task: &Task, setup: &Setup) -> Event {
        let mut versions = version::built_from();
        if let Some(role) = self.roles.get(&task.role) {
            versions.extend(skills::digests(&role.procedures()));
        }
        Event::AgentStarted {
            task: task.id.clone(),
            role: task.role.clone(),
            agent: setup.as_text(),
            host: self.settings.host.as_text().to_string(),
            versions,
        }
    }
}

/// Write down on a task that its agent started, and in which conversation. `before` is
/// the conversation that the task had until then.
fn record_agent(task: &mut Task, arrival: &Arrival, before: Option<&Conversation>) {
    let Arrival::Started(conversation) = arrival else {
        return;
    };
    task.agent_started = true;
    if conversation.is_some() {
        task.conversation = conversation.clone();
    } else if task.conversation.as_ref() == before {
        // The program names the new one by its hook. If it has done so already, the
        // name is on the task and stays.
        task.conversation = None;
    }
}
