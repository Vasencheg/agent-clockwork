//! The journal of a board: one JSON line for each thing that happened. The domain has
//! no clock, so the time is added here. An agent that goes on is told from here what
//! happened meanwhile.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use chrono::{DateTime, FixedOffset, Local, SecondsFormat, Utc};
use cwk_domain::actor::Actor;
use cwk_domain::event::Event;
use cwk_domain::failure::{Result, fail};
use cwk_domain::names::TaskId;
use cwk_domain::question::Audience;
use cwk_domain::stage::Stage;
use serde_json::Value;

use crate::store::file_failure;

const FILE_NAME: &str = "journal.jsonl";

/// The field with the terminal that a command was typed in.
const TYPED_AT: &str = "typed at";

// The events that are read again.
const MOVED: &str = "task moved";
const ANSWERED: &str = "question answered";
const LIFTED: &str = "task lifted";
const STARTED: &str = "agent started";
const CARRIED_ON: &str = "agent carried on";

/// What an agent does not know yet about its task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum News {
    Answered,
    Lifted,
    Returned,
}

/// Write down what happened. `typed_at` is the terminal of the agent that did it.
pub fn append(root: &Path, events: &[Event], typed_at: Option<&str>) -> Result<()> {
    if events.is_empty() {
        return Ok(());
    }
    let time = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, false);
    let mut lines = String::new();
    for event in events {
        let mut fields = vec![("at", time.clone())];
        fields.extend(fields_of(event));
        fields.extend(typed_at.map(|place| (TYPED_AT, place.to_string())));
        let write = |(name, text): (&str, String)| {
            format!("\"{name}\": {}", Value::String(text))
        };
        let mut fields: Vec<String> = fields.into_iter().map(write).collect();
        if let Event::AgentStarted { versions, .. } = event {
            let versions = versions.iter();
            fields.extend(
                versions.map(|(name, value)| {
                    write((&format!("under.{name}"), value.clone()))
                }),
            );
        }
        lines.push_str(&format!("{{{}}}\n", fields.join(", ")));
    }
    let path = root.join(FILE_NAME);
    let file = OpenOptions::new().append(true).create(true).open(&path);
    let written = file.and_then(|mut file| file.write_all(lines.as_bytes()));
    written.map_err(|error| file_failure(&path, &error))
}

/// Return what happened in one line: each task with what became of it.
pub fn headline(events: &[Event]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for event in events {
        let fields = fields_of(event);
        let text = |key: &str| {
            let field = fields.iter().find(|(name, _)| *name == key);
            field.map(|(_, text)| text.as_str())
        };
        let act = text("what").unwrap_or_default();
        let part = match (text("task"), act) {
            (Some(task), MOVED) => {
                format!("{task}: {}", text("to").unwrap_or_default())
            }
            (Some(task), _) => format!("{task}: {act}"),
            (None, _) => act.to_string(),
        };
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    parts.join(", ")
}

/// Return an event as names with their texts.
fn fields_of(event: &Event) -> Vec<(&'static str, String)> {
    match event {
        Event::ContractWithdrawn { contract, reason } => vec![
            ("what", "contract withdrawn".to_string()),
            ("task", contract.task.to_string()),
            ("contract", contract.name.to_string()),
            ("because", reason.clone()),
        ],
        Event::TaskMoved { task, before, after, report } => {
            let mut fields = vec![
                ("what", MOVED.to_string()),
                ("task", task.to_string()),
                ("from", before.recorded_name().to_string()),
                ("to", after.recorded_name().to_string()),
            ];
            if !report.is_empty() {
                fields.push(("report", report.clone()));
            }
            fields
        }
        Event::ContractDelivered { contract } => vec![
            ("what", "contract delivered".to_string()),
            ("task", contract.task.to_string()),
            ("contract", contract.name.to_string()),
        ],
        Event::BranchNamed { task, before, after } => vec![
            ("what", "branch named".to_string()),
            ("task", task.to_string()),
            ("from", before.as_ref().map(ToString::to_string).unwrap_or_default()),
            ("to", after.to_string()),
        ],
        // Git keeps what was changed.
        Event::StepTaken { task, role, step } => vec![
            ("what", "step taken".to_string()),
            ("task", task.to_string()),
            ("role", role.to_string()),
            ("commit", step.commit.clone()),
            ("said", step.message.clone()),
        ],
        Event::TaskHalted { task, halt } => vec![
            ("what", "task halted".to_string()),
            ("task", task.to_string()),
            ("kind", halt.kind.as_text().to_string()),
            ("because", halt.reason.clone()),
        ],
        Event::TaskLifted { task } => {
            vec![("what", LIFTED.to_string()), ("task", task.to_string())]
        }
        Event::QuestionAsked { task, audience } => {
            let audience = match audience {
                Audience::Role(role) => role.to_string(),
                Audience::Person => "the person".to_string(),
            };
            vec![
                ("what", "question asked".to_string()),
                ("task", task.to_string()),
                ("to", audience),
            ]
        }
        Event::QuestionAnswered { task, author } => {
            let author = match author {
                Actor::Agent(role) => role.to_string(),
                Actor::Person(name) => name.clone(),
            };
            vec![
                ("what", ANSWERED.to_string()),
                ("task", task.to_string()),
                ("by", author),
            ]
        }
        Event::NewFilesTaken { task, files } => vec![
            ("what", "new files taken".to_string()),
            ("task", task.to_string()),
            ("files", files.join(", ")),
        ],
        Event::AgentStarted { task, role, agent, host, .. } => vec![
            ("what", STARTED.to_string()),
            ("task", task.to_string()),
            ("role", role.to_string()),
            ("agent", agent.clone()),
            ("host", host.clone()),
        ],
        Event::AgentLeftRunning { agent } => vec![
            ("what", "agent left running was ended".to_string()),
            ("seat", agent.clone()),
        ],
        Event::RoomEntered { role, is_resumed, because } => vec![
            ("what", "room entered".to_string()),
            ("role", role.to_string()),
            (
                "conversation",
                if *is_resumed { "carried on" } else { "new" }.to_string(),
            ),
            ("because", because.clone()),
        ],
        Event::AgentCarriedOn { task, role } => vec![
            ("what", CARRIED_ON.to_string()),
            ("task", task.to_string()),
            ("role", role.to_string()),
        ],
        Event::CallTold { task, recipient, reason, proposal } => {
            let mut fields = vec![("what", "somebody told".to_string())];
            fields.extend(task.as_ref().map(|task| ("task", task.to_string())));
            fields.extend(proposal.as_ref().map(|id| ("proposal", id.to_string())));
            fields.push(("whom", recipient.clone()));
            fields.push(("why", reason.as_text().to_string()));
            fields
        }
        Event::MotorStarted { slots, interval } => vec![
            ("what", "motor started".to_string()),
            ("slots", slots.to_string()),
            ("every", interval.to_string()),
        ],
        Event::MotorStopped { because } => {
            vec![("what", "motor stopped".to_string()), ("because", because.clone())]
        }
        Event::AgentNotTold { task, because, .. } => vec![
            ("what", "agent not told".to_string()),
            ("task", task.to_string()),
            ("because", because.clone()),
        ],
        Event::FollowUpFailed { because, .. } => {
            vec![("what", "follow-up failed".to_string()), ("because", because.clone())]
        }
        Event::FolderRemoved { folder } => {
            vec![("what", "folder removed".to_string()), ("folder", folder.clone())]
        }
        Event::FolderNotRemoved { folder, because } => vec![
            ("what", "folder not removed".to_string()),
            ("folder", folder.clone()),
            ("why", because.clone()),
        ],
        Event::BranchDeleted { branch } => {
            vec![("what", "branch deleted".to_string()), ("branch", branch.to_string())]
        }
        Event::TaskEdited { task, old_brief, added_needs, removed_needs } => {
            let mut fields =
                vec![("what", "task edited".to_string()), ("task", task.to_string())];
            fields.extend(old_brief.clone().map(|brief| ("brief-before", brief)));
            for (name, needs) in
                [("needs-added", added_needs), ("needs-removed", removed_needs)]
            {
                if !needs.is_empty() {
                    let needs: Vec<_> = needs.iter().map(ToString::to_string).collect();
                    fields.push((name, needs.join(", ")));
                }
            }
            fields
        }
        Event::PriorityChanged { task, before, after } => vec![
            ("what", "priority changed".to_string()),
            ("task", task.to_string()),
            ("from", before.as_text().to_string()),
            ("to", after.as_text().to_string()),
        ],
        Event::ProposalFiled { proposal, author } => vec![
            ("what", "proposal filed".to_string()),
            ("proposal", proposal.to_string()),
            ("by", author.to_string()),
        ],
        Event::ProposalResolved { proposal, became } => vec![
            ("what", "proposal resolved".to_string()),
            ("proposal", proposal.to_string()),
            ("became", became.as_ref().map(ToString::to_string).unwrap_or_default()),
        ],
        Event::EvidenceKept { task, role, name } => vec![
            ("what", "evidence kept".to_string()),
            ("task", task.to_string()),
            ("role", role.to_string()),
            ("name", name.clone()),
        ],
        Event::NoteWritten { role, topic, author, is_corrected } => vec![
            ("what", "note written".to_string()),
            ("role", role.to_string()),
            ("topic", topic.to_string()),
            ("by", author.to_string()),
            ("how", if *is_corrected { "corrected" } else { "first" }.to_string()),
        ],
        Event::RoleInstalled { role } => {
            vec![("what", "role installed".to_string()), ("role", role.to_string())]
        }
        Event::ResourceDeclared { resource, capacity } => vec![
            ("what", "resource declared".to_string()),
            ("resource", resource.to_string()),
            ("capacity", capacity.to_string()),
        ],
        Event::ResourceUndeclared { resource } => vec![
            ("what", "resource undeclared".to_string()),
            ("resource", resource.to_string()),
        ],
    }
}

/// When each task moved last.
#[derive(Debug, Clone, Default)]
pub struct LastMoves {
    /// The IDs, the one that moved last first.
    pub order: Vec<String>,
    /// In the time of this machine.
    pub moments: BTreeMap<String, DateTime<FixedOffset>>,
}

/// The events of a journal, the oldest first.
pub struct Journal {
    events: Vec<Value>,
}

impl Journal {
    /// Read the journal of a board. A line that is damaged is left out.
    pub fn read(root: &Path) -> Result<Journal> {
        let path = root.join(FILE_NAME);
        if !path.exists() {
            return Ok(Journal { events: Vec::new() });
        }
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => return fail(format!("{}: {error}", path.display())),
        };
        let text = String::from_utf8_lossy(&bytes);
        let events = text.lines().filter_map(|line| serde_json::from_str(line).ok());
        Ok(Journal { events: events.collect() })
    }

    /// Return the events about a task that went to another stage.
    fn moves(&self) -> impl Iterator<Item = &Value> {
        self.events.iter().filter(|event| event["what"] == MOVED)
    }

    /// Return when each task moved last.
    pub fn last_moves(&self) -> LastMoves {
        let mut last = LastMoves::default();
        for event in self.moves() {
            let moment = DateTime::parse_from_rfc3339(text_of(event, "at"));
            if let Ok(moment) = moment {
                let task = text_of(event, "task").to_string();
                last.order.retain(|other| *other != task);
                last.order.insert(0, task.clone());
                let moment = moment.with_timezone(&Local).fixed_offset();
                last.moments.insert(task, moment);
            }
        }
        last
    }

    /// Return what happened to a task since its agent was started or told last, the
    /// latest at the end. What was typed in the terminal `reader` is known there.
    pub fn untold_news(&self, id: &TaskId, reader: Option<&str>) -> Vec<News> {
        let id = id.to_string();
        let mut news = Vec::new();
        for event in self.events.iter().filter(|event| text_of(event, "task") == id) {
            let latest = match text_of(event, "what") {
                STARTED | CARRIED_ON => {
                    news.clear();
                    continue;
                }
                ANSWERED => News::Answered,
                LIFTED => News::Lifted,
                MOVED if is_return(event) => News::Returned,
                _ => continue,
            };
            if reader.is_none_or(|reader| text_of(event, TYPED_AT) != reader) {
                news.retain(|kind| *kind != latest);
                news.push(latest);
            }
        }
        news
    }

    /// Return the latest report of the work on a task, or an empty text. The remark
    /// made when it was accepted is not a report of the work.
    pub fn last_report(&self, id: &TaskId) -> String {
        let name = id.to_string();
        let reports = self
            .moves()
            .filter(|event| {
                text_of(event, "task") == name
                    && event["to"] != Stage::Closed.recorded_name()
            })
            .map(|event| text_of(event, "report"))
            .filter(|report| !report.is_empty());
        reports.last().unwrap_or_default().to_string()
    }
}

/// Return whether finished work was sent back, and not accepted or given up. A goal is
/// in progress again, and other work is new.
fn is_return(event: &Value) -> bool {
    let open = [Stage::New, Stage::InProgress].map(Stage::recorded_name);
    event["from"] == Stage::Fixed.recorded_name()
        && open.iter().any(|stage| event["to"] == *stage)
}

fn text_of<'a>(event: &'a Value, key: &str) -> &'a str {
    event[key].as_str().unwrap_or_default()
}
