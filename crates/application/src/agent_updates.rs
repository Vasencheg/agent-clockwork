//! Tell agents what changed on their tasks while they did not look.
//!
//! An answer, a lifted stop or a return is news. An idle agent hears it at once; a busy
//! one is left alone and hears it later.

use std::path::Path;

use cwk_adapters::journal::{Journal, News};
use cwk_adapters::prompts;
use cwk_adapters::settings::Settings;
use cwk_adapters::{delivery_log, motor, providers, room_file, worktrees};
use cwk_domain::agent_status::AgentStatus;
use cwk_domain::board::Board;
use cwk_domain::call::{plan_record, stop_record};
use cwk_domain::change::Change;
use cwk_domain::event::Event;
use cwk_domain::failure::{Remedy, Result};
use cwk_domain::prompt::render;
use cwk_domain::room::Room;
use cwk_domain::stage::Stage;
use cwk_domain::task::Task;

use crate::bookkeeping;
use crate::folders::Folders;
use crate::room_keeper::RoomKeeper;
use crate::round::TaskOutcomes;

/// Tells the agents on one board.
pub struct AgentUpdates<'a> {
    pub root: &'a Path,
    pub settings: &'a Settings,
    pub board: &'a Board,
    /// Where the agent works that made the change. It knows of it.
    pub caller: Option<&'a str>,
}

impl AgentUpdates<'_> {
    /// Tell the agents of tasks that were stopped or can go on. Each pair is a task
    /// before the change and after it.
    pub fn announce(&self, changed: &[(&Task, &Task)]) -> Result<Vec<Event>> {
        let mut events = Vec::new();
        for (before, task) in changed {
            let is_stopped = task.stopped_by.is_some();
            let is_new_stop = is_stopped && before.stopped_by.is_none();
            let is_known = self.caller == Some(task.id.to_string().as_str());
            let has_to_hear = if is_stopped {
                is_new_stop && !is_known
            } else {
                task.was_unblocked(before)
            };
            if !has_to_hear {
                continue;
            }
            // Until it is written down, a round of the motor would tell it too.
            let _lock = delivery_log::lock_deliveries(self.root)?;
            let event = if is_stopped {
                self.tell_stopped(task)?
            } else {
                self.tell_news(task)?
            };
            if let Some(event) = event {
                bookkeeping::write_down(self.root, std::slice::from_ref(&event), None)?;
                events.push(event);
            }
        }
        Ok(events)
    }

    /// Ask the agents to commit that were busy when their task was stopped, each once.
    pub fn tell_stopped_agents(&self) -> Result<Vec<Event>> {
        let mut events = Vec::new();
        for task in self.board.tasks().filter(|task| self.board.is_leaf(&task.id)) {
            if task.stopped_by.is_none() {
                continue;
            }
            let _lock = delivery_log::lock_deliveries(self.root)?;
            if !self.is_idle(task) {
                continue;
            }
            if let Some(event) = self.tell_stopped(task)? {
                self.write_down_once(task, &event)?;
                events.push(event);
            }
        }
        Ok(events)
    }

    /// Tell the planners of goals in progress what they have not heard, if they wait
    /// for a message.
    pub fn tell_waiting_planners(&self) -> Result<Vec<Event>> {
        let mut events = Vec::new();
        for task in self.board.tasks() {
            if task.stage != Stage::InProgress
                || !task.can_continue()
                || self.board.is_leaf(&task.id)
            {
                continue;
            }
            let _lock = delivery_log::lock_deliveries(self.root)?;
            let agent = task.id.to_string();
            let news = Journal::read(self.root)?.untold_news(&task.id, Some(&agent));
            if news.is_empty() || !self.is_idle(task) {
                continue;
            }
            let event = told_event(task, self.send_news(task, &agent, &news)?);
            self.write_down_once(task, &event)?;
            events.push(event);
        }
        Ok(events)
    }

    /// Bring the agent in the room the news of its tasks, and start it for them if none
    /// is there. Return each task with news and whether it was told.
    pub fn bring_news_to_room(&self, keeper: &RoomKeeper) -> Result<TaskOutcomes> {
        let mut outcomes = TaskOutcomes::new();
        let Some(room) = room_file::read(self.root)? else {
            return Ok(outcomes);
        };
        for task in self.board.tasks() {
            if !task.can_continue()
                || !self.board.is_heard_in_room(task, &room.role)
                || task.stage == Stage::InProgress && self.has_own_agent(task)
            {
                continue;
            }
            let _lock = delivery_log::lock_deliveries(self.root)?;
            if let Some(outcome) = self.bring_news_of(task, keeper)? {
                outcomes.push((task.id.clone(), outcome));
            }
        }
        Ok(outcomes)
    }

    /// Return `None` if there is no news, or the agent in the room is busy.
    fn bring_news_of(
        &self,
        task: &Task,
        keeper: &RoomKeeper,
    ) -> Result<Option<Result<Change>>> {
        // Read again: its conversation changes with each start.
        let Some(room) = room_file::read(self.root)? else {
            return Ok(None);
        };
        let (agent, id) = (room.id.to_string(), task.id.to_string());
        let news = Journal::read(self.root)?.untold_news(&task.id, Some(&agent));
        let host = self.settings.host;
        let status = host.status_of(&agent, self.root);
        if news.is_empty() || status.is_busy() {
            return Ok(None);
        }
        let changed = changes_text(task, &news);
        let values = [("TASK", &*id), ("CHANGED", &*changed)];
        let text = render(prompts::CHANGES, &prompts::read(self.root)?, &values)?;
        let because = format!("news of {id}");
        if let Err(failure) = keeper.send_text(host, &room, &status, &text, &because) {
            return Ok(Some(Err(failure)));
        }
        self.record_plan(task, &room)?;
        let event = told_event(task, Ok(()));
        bookkeeping::write_down(self.root, std::slice::from_ref(&event), None)?;
        Ok(Some(Ok(Change { events: vec![event], ..Change::default() })))
    }

    /// The news says that there is work to plan, so that counts as told too.
    fn record_plan(&self, task: &Task, room: &Room) -> Result<()> {
        let record = plan_record(task, &room.role);
        delivery_log::update_told_calls(self.root, &[record], |_| false)
    }

    /// Write down what a round did. An agent that still could not be told is written
    /// down in the first round only.
    fn write_down_once(&self, task: &Task, event: &Event) -> Result<()> {
        if matches!(event, Event::AgentNotTold { .. })
            && delivery_log::failed_starts(self.root).contains_key(&task.id)
        {
            return Ok(());
        }
        bookkeeping::write_down(self.root, std::slice::from_ref(event), None)
    }

    fn is_idle(&self, task: &Task) -> bool {
        self.settings.host.status_of(&task.id.to_string(), self.root).is_idle()
    }

    /// Return whether the task has an agent of its own now, whatever it does.
    fn has_own_agent(&self, task: &Task) -> bool {
        !self.settings.host.status_of(&task.id.to_string(), self.root).is_absent()
    }

    /// Ask an idle agent to commit, or say how a busy one learns of the stop. One that
    /// was asked already is left alone. The caller has locked the deliveries.
    fn tell_stopped(&self, task: &Task) -> Result<Option<Event>> {
        let Some(halt) = task.stopped_by.as_ref() else {
            return Ok(None);
        };
        let record = stop_record(task, halt);
        if task.stage != Stage::InProgress
            || delivery_log::told_calls(self.root).0.contains(&record)
        {
            return Ok(None);
        }
        let agent = task.id.to_string();
        let status = self.settings.host.status_of(&agent, self.root);
        match status {
            AgentStatus::Idle { .. } => {
                let files = self.uncommitted_files(task)?;
                if files.is_empty() {
                    return Ok(None);
                }
                let values =
                    [("TASK", &*agent), ("REASON", &*halt.reason), ("FILES", &*files)];
                let text =
                    render(prompts::STOPPED, &prompts::read(self.root)?, &values)?;
                if let Err(failure) = self.settings.host.send_text(&agent, &text) {
                    return Ok(Some(not_told_event(task, failure.because, None)));
                }
                delivery_log::update_told_calls(self.root, &[record], |_| false)?;
                Ok(None)
            }
            AgentStatus::Starting | AgentStatus::Working { .. } => {
                let program = task
                    .conversation
                    .as_ref()
                    .map(|conversation| conversation.provider);
                let event = if program.is_some_and(providers::asks_before_commands) {
                    let because = "the agent is busy; its next shell command is refused \
                                   with the reason";
                    not_told_event(task, because, None)
                } else {
                    let because =
                        "the agent is busy and cannot be told before its turn ends.";
                    not_told_event(
                        task,
                        because,
                        Some(Remedy::TellAgent(task.id.clone())),
                    )
                };
                Ok(Some(event))
            }
            AgentStatus::Exited { .. }
            | AgentStatus::NotStarted
            | AgentStatus::Untracked { .. } => Ok(None),
            AgentStatus::Blocked { .. }
            | AgentStatus::Faulted { .. }
            | AgentStatus::Unreported { .. }
            | AgentStatus::Unreachable { .. } => {
                Ok(Some(not_told_event(task, self.delay_reason(&status), None)))
            }
        }
    }

    /// Tell the agent of a task what is new, or the one in the room where the task has
    /// none. Return `None` where no agent is to be told now.
    fn tell_news(&self, task: &Task) -> Result<Option<Event>> {
        let journal = Journal::read(self.root)?;
        if task.stage == Stage::InProgress {
            let agent = task.id.to_string();
            let status = self.settings.host.status_of(&agent, self.root);
            if !status.is_absent() {
                let news = journal.untold_news(&task.id, Some(&agent));
                if news.is_empty() {
                    return Ok(None);
                }
                if !status.is_idle() {
                    return Ok(Some(not_told_event(
                        task,
                        self.delay_reason(&status),
                        None,
                    )));
                }
                let sent = self.send_news(task, &agent, &news)?;
                return Ok(Some(told_event(task, sent)));
            }
        }
        let Some(room) = room_file::read(self.root)? else {
            return Ok(None);
        };
        let news = journal.untold_news(&task.id, Some(&room.id.to_string()));
        if news.is_empty() || !self.board.is_heard_in_room(task, &room.role) {
            return Ok(None);
        }
        self.tell_room(&room, task, &news).map(Some)
    }

    fn tell_room(&self, room: &Room, task: &Task, news: &[News]) -> Result<Event> {
        let agent = room.id.to_string();
        let status = self.settings.host.status_of(&agent, self.root);
        match status {
            AgentStatus::Idle { .. } => {
                let sent = self.send_news(task, &agent, news)?;
                if sent.is_ok() {
                    self.record_plan(task, room)?;
                }
                Ok(told_event(task, sent))
            }
            AgentStatus::Untracked { because } => {
                Ok(not_told_event(task, because, None))
            }
            AgentStatus::Exited { .. } | AgentStatus::NotStarted => {
                Ok(if motor::running(self.root).is_some() {
                    let because = "no agent is in the room; the motor will start it \
                                   with the news";
                    not_told_event(task, because, None)
                } else {
                    let because =
                        "no agent is in the room, and no motor runs to start it.";
                    not_told_event(task, because, Some(Remedy::OpenRoom))
                })
            }
            AgentStatus::Starting
            | AgentStatus::Working { .. }
            | AgentStatus::Blocked { .. }
            | AgentStatus::Faulted { .. }
            | AgentStatus::Unreported { .. }
            | AgentStatus::Unreachable { .. } => {
                Ok(not_told_event(task, self.delay_reason(&status), None))
            }
        }
    }

    /// Send what is new on a task to an idle agent. The inner result is what its
    /// terminal says to it.
    fn send_news(&self, task: &Task, agent: &str, news: &[News]) -> Result<Result<()>> {
        let text = news_text(self.root, task, agent, news)?;
        Ok(self.settings.host.send_text(agent, &text))
    }

    /// Return the files that a stopped task has to commit before it gives way.
    fn uncommitted_files(&self, task: &Task) -> Result<String> {
        let folders = Folders::find(worktrees::project_of(self.root)?)?;
        let has_folder_for_each = self.settings.has_folder_for_each_branch;
        let base = self.settings.base()?;
        let state = folders.state_for(task, self.board, base, has_folder_for_each);
        let files =
            state.map(|state| self.board.uncommitted_files(task, &state).join(", "));
        Ok(files.unwrap_or_default())
    }

    /// Say why an agent cannot be told now, and whether it is told later.
    fn delay_reason(&self, status: &AgentStatus) -> String {
        let reason = match status {
            AgentStatus::Starting | AgentStatus::Working { .. } => "the agent is busy",
            AgentStatus::Blocked { .. } => {
                "the agent waits at a dialog in its terminal"
            }
            AgentStatus::Faulted { .. } => {
                "the agent stopped on an error, see its terminal"
            }
            AgentStatus::Idle { .. }
            | AgentStatus::Exited { .. }
            | AgentStatus::NotStarted
            | AgentStatus::Unreported { .. }
            | AgentStatus::Untracked { .. }
            | AgentStatus::Unreachable { .. } => "the state of the agent is not known",
        };
        if motor::running(self.root).is_some() {
            format!("{reason}; it is told once it waits for a message")
        } else {
            format!("{reason}, and no motor runs to tell it later")
        }
    }
}

/// Return the message that tells an agent what is new on a task, and where its whole
/// prompt is.
pub fn news_text(
    root: &Path,
    task: &Task,
    agent: &str,
    news: &[News],
) -> Result<String> {
    let id = task.id.to_string();
    let directive = prompts::directive_path(root, agent).display().to_string();
    let changed = changes_text(task, news);
    let values = [("TASK", &*id), ("PROMPT", &*directive), ("CHANGED", &*changed)];
    render(prompts::UPDATE_FOR_AGENT, &prompts::read(root)?, &values)
}

/// Return what is new on a task, for its agent to read.
pub fn changes_text(task: &Task, news: &[News]) -> String {
    let answer = task.question.as_ref().and_then(|question| question.answer.as_ref());
    let paragraph = |kind: &News| match kind {
        News::Answered => answer.map(|answer| {
            let author = answer.author_text();
            format!("Your question was answered by {author}:\n\n{}", answer.text)
        }),
        News::Lifted => Some("The task was stopped and may go on now.".to_string()),
        News::Returned => {
            Some(format!("The task was sent back to you:\n\n{}", task.why_returned()))
        }
    };
    let paragraphs: Vec<String> = news.iter().filter_map(paragraph).collect();
    if paragraphs.is_empty() {
        return "You stopped before it was handed over.".to_string();
    }
    paragraphs.join("\n\n")
}

fn told_event(task: &Task, sent: Result<()>) -> Event {
    match sent {
        Ok(()) => {
            Event::AgentCarriedOn { task: task.id.clone(), role: task.role.clone() }
        }
        Err(failure) => not_told_event(task, failure.because, None),
    }
}

fn not_told_event(
    task: &Task,
    because: impl Into<String>,
    remedy: Option<Remedy>,
) -> Event {
    Event::AgentNotTold { task: task.id.clone(), because: because.into(), remedy }
}
