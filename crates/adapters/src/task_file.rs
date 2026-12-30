//! Write a task as the text of its file, and read it back.
//!
//! Fields that say nothing are left out, so that a person finds what matters.

use chrono::{DateTime, SecondsFormat, Utc};
use cwk_domain::actor::Actor;
use cwk_domain::contract::{
    BuiltOn, Contract, ContractRef, ContractType, Delivery, Provenance, ProvenanceKind,
};
use cwk_domain::failure::{Failure, Result, fail};
use cwk_domain::names::{BranchName, ContractName, ResourceId, RoleName, TaskId};
use cwk_domain::question::{Answer, Audience, MergeRequest, Question};
use cwk_domain::stage::{Priority, Stage, TaskKind};
use cwk_domain::task::{Halt, HaltKind, Step, Task};
use serde_json::{Map, Value, json};

use crate::conversation_fields;
use crate::fenced::{self, Fields};

/// Return the text of the file of a task.
pub fn write(task: &Task) -> String {
    let mut header = Map::new();
    let mut set = |key: &str, value: Value| {
        header.insert(key.to_string(), value);
    };
    set("id", json!(task.id.to_string()));
    set("title", json!(task.title));
    set("role", json!(task.role.to_string()));
    set("kind", json!(task.kind.as_text()));
    set("stage", json!(task.stage.recorded_name()));
    set("priority", json!(task.priority.as_text()));
    if let Some(moment) = task.added.and_then(DateTime::from_timestamp_millis) {
        set("added", json!(write_moment(moment)));
    }
    if let Some(author) = &task.created_by {
        set("created-by", write_actor(author));
    }
    if !task.steps.is_empty() {
        let write = |step: &Step| json!({"commit": step.commit, "said": step.message});
        set("steps", task.steps.iter().map(write).collect());
    }
    for (key, count) in [
        ("agents-lost", task.agents_lost),
        ("sent-back", task.sent_back),
        ("put-to-person", task.questions_to_person),
    ] {
        if count > 0 {
            set(key, json!(count));
        }
    }
    if !task.built_on.is_empty() {
        set("built-on", task.built_on.iter().map(write_built_on).collect());
    }
    if let Some(conversation) = &task.conversation {
        set("conversation", conversation_fields::write(conversation));
    }
    if task.agent_started {
        set("agent-started", json!(true));
    }
    if let Some(parent) = &task.parent {
        set("parent", json!(parent.to_string()));
    }
    if let Some(branch) = &task.branch {
        set("branch", json!(branch.to_string()));
    }
    if let Some(halt) = &task.stopped_by {
        set("halt", json!({"kind": halt.kind.as_text(), "reason": halt.reason}));
    }
    if !task.provides.is_empty() {
        set("provides", task.provides.iter().map(write_contract).collect());
    }
    if !task.requires.is_empty() {
        let requires = task.requires.iter();
        let requires = requires.map(|source| Value::Object(write_reference(source)));
        set("requires", requires.collect());
    }
    if !task.resources.is_empty() {
        let names = task.resources.iter().map(ResourceId::to_string);
        set("resources", names.collect());
    }
    if let Some(question) = &task.question {
        set("question", write_question(question));
    }
    fenced::write(header, &task.brief)
}

fn write_moment(moment: DateTime<Utc>) -> String {
    moment.to_rfc3339_opts(SecondsFormat::Millis, false)
}

fn write_actor(actor: &Actor) -> Value {
    match actor {
        Actor::Agent(role) => json!({"role": role.to_string()}),
        Actor::Person(name) => json!({"person": name}),
    }
}

fn write_reference(source: &ContractRef) -> Map<String, Value> {
    let mut fields = Map::new();
    fields.insert("task".to_string(), json!(source.task.to_string()));
    fields.insert("name".to_string(), json!(source.name.to_string()));
    fields
}

fn write_built_on(used: &BuiltOn) -> Value {
    let mut fields = write_reference(&used.source);
    if let Some(round) = used.round {
        fields.insert("round".to_string(), json!(round));
    }
    fields.extend(write_delivery(&used.delivery));
    Value::Object(fields)
}

fn write_contract(contract: &Contract) -> Value {
    let mut fields = Map::new();
    fields.insert("name".to_string(), json!(contract.name.to_string()));
    fields.insert("type".to_string(), json!(contract.kind.to_string()));
    if let Some(delivery) = &contract.delivery {
        fields.insert("delivered".to_string(), Value::Object(write_delivery(delivery)));
    }
    Value::Object(fields)
}

fn write_delivery(delivery: &Delivery) -> Map<String, Value> {
    let (kind, source, commit) = match &delivery.provenance {
        Provenance::Code { source, commit } => {
            (ProvenanceKind::Code, source, Some(commit))
        }
        Provenance::Hand { source } => (ProvenanceKind::Hand, source, None),
        Provenance::Outside { source } => (ProvenanceKind::Outside, source, None),
    };
    let mut fields = Map::new();
    fields.insert("value".to_string(), json!(delivery.value));
    fields.insert("by".to_string(), json!(kind.as_text()));
    fields.insert("source".to_string(), json!(source));
    if let Some(commit) = commit {
        fields.insert("commit".to_string(), json!(commit));
    }
    fields
}

fn write_question(question: &Question) -> Value {
    let mut fields = Map::new();
    let mut set = |key: &str, value: Value| {
        fields.insert(key.to_string(), value);
    };
    set("text", json!(question.text));
    set(
        "to",
        match &question.audience {
            Audience::Role(role) => json!(role.to_string()),
            Audience::Person => Value::Null,
        },
    );
    if let Some(merge) = &question.merge {
        set(
            "merge",
            json!({
                "branch": merge.branch.to_string(),
                "commit": merge.commit,
                "into": merge.base.to_string(),
            }),
        );
    }
    if let Some(answer) = &question.answer {
        set("answer", json!(answer.text));
        if question.merge.is_some() {
            set("agreed", json!(answer.is_agreed));
        }
        if let Some(author) = &answer.author {
            set("answered-by", write_actor(author));
        }
    }
    Value::Object(fields)
}

/// Return the task that a file holds.
pub fn read(text: &str) -> Result<Task> {
    let (header, brief) = fenced::read(text)?;
    let kind = header.optional_text("kind")?.unwrap_or("task");
    let stage = header.text("stage")?;
    let priority = header.text("priority")?;
    let task = Task {
        id: TaskId::new(header.text("id")?)?,
        role: RoleName::new(header.text("role")?)?,
        kind: known(TaskKind::from_text(kind), kind, "kind of task")?,
        title: header.text("title")?.to_string(),
        brief,
        stage: known(Stage::from_text(stage), stage, "stage")?,
        parent: header.optional_text("parent")?.map(TaskId::new).transpose()?,
        stopped_by: header.fields("halt")?.as_ref().map(read_halt).transpose()?,
        provides: read_each(&header, "provides", "a contract", read_contract)?,
        requires: read_each(&header, "requires", "a requirement", read_reference)?,
        resources: header
            .list("resources")?
            .iter()
            .map(read_resource)
            .collect::<Result<_>>()?,
        priority: known(Priority::from_text(priority), priority, "priority")?,
        added: header.optional_text("added")?.map(read_moment).transpose()?,
        created_by: read_actor(&header, "created-by")?,
        branch: header.optional_text("branch")?.map(BranchName::new).transpose()?,
        question: header.fields("question")?.as_ref().map(read_question).transpose()?,
        steps: read_each(&header, "steps", "a step", read_step)?,
        agents_lost: header.count("agents-lost")?,
        sent_back: header.count("sent-back")?,
        questions_to_person: header.count("put-to-person")?,
        built_on: read_each(&header, "built-on", "the recorded inputs", read_built_on)?,
        conversation: conversation_fields::read(header.get("conversation"))?,
        agent_started: header.flag("agent-started")?,
    };
    task.checked()
}

/// Return the value, or refuse the word that names none.
fn known<T>(value: Option<T>, word: &str, kind: &str) -> Result<T> {
    value.ok_or_else(|| Failure::new(format!("'{word}' is not a known {kind}")))
}

/// Read each entry of a list of fields.
fn read_each<T>(
    header: &Fields,
    key: &str,
    label: &str,
    read: fn(&Fields) -> Result<T>,
) -> Result<Vec<T>> {
    header.list_of_fields(key, label)?.iter().map(read).collect()
}

fn read_resource(value: &Value) -> Result<ResourceId> {
    match value {
        Value::String(name) => ResourceId::new(name),
        _ => fail("a resource is named in words"),
    }
}

fn read_halt(fields: &Fields) -> Result<Halt> {
    let word = fields.text("kind")?;
    let kind = known(HaltKind::from_text(word), word, "kind of halt")?;
    Halt { kind, reason: fields.text("reason")?.to_string() }.checked()
}

/// Read a time with its offset. Without one, two machines would read two times.
fn read_moment(text: &str) -> Result<i64> {
    match DateTime::parse_from_rfc3339(text) {
        Ok(moment) => Ok(moment.timestamp_millis()),
        Err(_) => fail(format!("added is not a valid time: '{text}'")),
    }
}

fn read_reference(fields: &Fields) -> Result<ContractRef> {
    Ok(ContractRef {
        task: TaskId::new(fields.text("task")?)?,
        name: ContractName::new(fields.text("name")?)?,
    })
}

fn read_contract(fields: &Fields) -> Result<Contract> {
    Ok(Contract {
        name: ContractName::new(fields.text("name")?)?,
        kind: ContractType::from_text(fields.text("type")?)?,
        delivery: fields
            .fields("delivered")?
            .as_ref()
            .map(read_delivery)
            .transpose()?,
    })
}

fn read_delivery(fields: &Fields) -> Result<Delivery> {
    let word = fields.text("by")?;
    let source = fields.text("source")?.to_string();
    let kind = ProvenanceKind::from_text(word);
    let provenance = match known(kind, word, "way to make a value")? {
        ProvenanceKind::Code => {
            Provenance::Code { source, commit: fields.text("commit")?.to_string() }
        }
        ProvenanceKind::Hand => Provenance::Hand { source },
        ProvenanceKind::Outside => Provenance::Outside { source },
    };
    let delivery = Delivery { value: fields.text("value")?.to_string(), provenance };
    delivery.checked()
}

fn read_built_on(fields: &Fields) -> Result<BuiltOn> {
    let has_round = fields.get("round").is_some();
    Ok(BuiltOn {
        source: read_reference(fields)?,
        delivery: read_delivery(fields)?,
        round: if has_round { Some(fields.count("round")?) } else { None },
    })
}

fn read_step(fields: &Fields) -> Result<Step> {
    let step = Step {
        message: fields.text("said")?.to_string(),
        commit: fields.text("commit")?.to_string(),
    };
    step.checked()
}

fn read_actor(fields: &Fields, key: &str) -> Result<Option<Actor>> {
    let Some(actor) = fields.fields(key)? else {
        return Ok(None);
    };
    Ok(Some(match actor.optional_text("role")? {
        Some(role) => Actor::Agent(RoleName::new(role)?),
        None => Actor::Person(actor.text("person")?.to_string()),
    }))
}

fn read_question(fields: &Fields) -> Result<Question> {
    let audience = match fields.get("to") {
        None | Some(Value::Null) => Audience::Person,
        Some(_) => Audience::Role(RoleName::new(fields.text("to")?)?),
    };
    let answer = match fields.optional_text("answer")? {
        None => None,
        Some(text) => Some(Answer {
            text: text.to_string(),
            author: read_actor(fields, "answered-by")?,
            // Anything but a clear yes is a no.
            is_agreed: fields.get("agreed") == Some(&Value::Bool(true)),
        }),
    };
    let question = Question {
        text: fields.text("text")?.to_string(),
        audience,
        merge: fields.fields("merge")?.as_ref().map(read_merge).transpose()?,
        answer,
    };
    question.checked()
}

fn read_merge(fields: &Fields) -> Result<MergeRequest> {
    Ok(MergeRequest {
        branch: BranchName::new(fields.text("branch")?)?,
        commit: fields.text("commit")?.to_string(),
        base: BranchName::new(fields.text("into")?)?,
    })
}
