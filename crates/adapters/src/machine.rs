//! What is in use on the whole machine: by the tasks of each project, and by the
//! person.
//!
//! Every board writes its own part, so that no motor has to judge the tasks of another
//! project. The file is in the folder of the machine, apart from the settings.

use std::fs::{self, File, TryLockError};
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use cwk_domain::failure::{Failure, Result, fail};
use cwk_domain::names::{ResourceId, TaskId};
use cwk_domain::resource::Claim;
use serde_json::{Map, Value, json};

use crate::fenced::{Fields, indented};
use crate::reserved_resources::{self, Reservations};
use crate::settings_file::machine_folder;
use crate::store::{file_failure, read_text, write_text};

const FOLDER: &str = "in-use";
const FILE_NAME: &str = "in-use.json";

/// How long another project may take to start an agent.
const LOCK_TIME: Duration = Duration::from_secs(5);

/// The time between two tries to get the lock.
const RETRY_TIME: Duration = Duration::from_millis(50);

/// What is in use on the machine.
#[derive(Debug, Clone, Default)]
pub struct MachineUsage {
    pub person: Reservations,
    /// The path of each board, and what its tasks hold.
    pub boards: Vec<(PathBuf, Vec<Claim>)>,
}

/// Keep other projects from starting anything as long as the returned file is open.
pub fn lock() -> Result<File> {
    let folder = machine_folder()?.join(FOLDER);
    fs::create_dir_all(&folder).map_err(|error| file_failure(&folder, &error))?;
    let file = File::open(&folder).map_err(|error| file_failure(&folder, &error))?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::Error(error)) => {
                return Err(file_failure(&folder, &error));
            }
            Err(TryLockError::WouldBlock) if start.elapsed() < LOCK_TIME => {
                thread::sleep(RETRY_TIME);
            }
            Err(TryLockError::WouldBlock) => {
                return fail(
                    "another project is starting an agent on this machine, and that \
                     takes long. Try again.",
                );
            }
        }
    }
}

/// Return what is in use. That is nothing before the first start.
pub fn read() -> Result<MachineUsage> {
    let path = machine_folder()?.join(FOLDER).join(FILE_NAME);
    if !path.is_file() {
        return Ok(MachineUsage::default());
    }
    let text = read_text(&path)?;
    let fields = Fields::from_json(&text, "the file");
    fields.and_then(|fields| from_fields(&fields)).map_err(|failure| {
        Failure::new(format!(
            "{} cannot be read, so nothing starts: {failure}. If no agent works on this \
             machine, delete it.",
            path.display()
        ))
    })
}

/// Replace what is in use. Call it while the lock is held.
pub fn write(usage: &MachineUsage) -> Result<()> {
    let mut boards = Map::new();
    for (root, claims) in usage.boards.iter().filter(|(_, claims)| !claims.is_empty()) {
        let claims = claims.iter().map(|claim| {
            let resources = claim.resources.iter().map(ToString::to_string);
            json!({
                "task": claim.task.to_string(),
                "resources": resources.collect::<Vec<_>>(),
                "slot": claim.takes_slot,
            })
        });
        boards.insert(root.display().to_string(), Value::Array(claims.collect()));
    }
    let mut fields = Map::new();
    let person = reserved_resources::as_fields(&usage.person);
    fields.insert("person".to_string(), Value::Object(person));
    fields.insert("boards".to_string(), Value::Object(boards));
    let path = machine_folder()?.join(FOLDER).join(FILE_NAME);
    write_text(&path, &format!("{}\n", indented(fields)))
}

fn from_fields(fields: &Fields) -> Result<MachineUsage> {
    let mut usage = MachineUsage::default();
    if let Some(person) = fields.fields("person")? {
        usage.person = reserved_resources::from_fields(&person)?;
    }
    if let Some(boards) = fields.fields("boards")? {
        for (root, _) in boards.all() {
            let claims = boards.list_of_fields(root, "a task")?;
            let claims = claims.iter().map(read_claim).collect::<Result<_>>()?;
            usage.boards.push((PathBuf::from(root), claims));
        }
    }
    Ok(usage)
}

fn read_claim(fields: &Fields) -> Result<Claim> {
    let mut resources = Vec::new();
    for name in fields.list("resources")? {
        resources.push(ResourceId::new(name.as_str().unwrap_or_default())?);
    }
    Ok(Claim {
        task: TaskId::new(fields.text("task")?)?,
        resources,
        takes_slot: fields.get("slot") != Some(&Value::Bool(false)),
    })
}
