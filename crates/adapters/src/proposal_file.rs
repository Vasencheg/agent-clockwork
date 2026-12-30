//! Write a proposal as the text of its file, and read it back. Finding and saving the
//! files is done in `store.rs`.

use cwk_domain::failure::{Result, fail};
use cwk_domain::names::{ProposalId, RoleName, TaskId};
use cwk_domain::proposal::{Proposal, Resolution};

use serde_json::{Map, Value, json};

use crate::fenced::{self, Fields};

// What the file says about the resolution of a proposal.
const OPEN: &str = "open";
const ACCEPTED: &str = "accepted";
const REJECTED: &str = "rejected";

/// Return the text of the file of a proposal.
pub fn write(proposal: &Proposal) -> String {
    let mut header = Map::new();
    let mut set = |key: &str, value: Value| header.insert(key.to_string(), value);
    set("id", json!(proposal.id.to_string()));
    set("title", json!(proposal.title));
    set("by", json!(proposal.author.to_string()));
    if let Some(task) = &proposal.task {
        set("about", json!(task.to_string()));
    }
    set(
        "resolution",
        match &proposal.resolution {
            Resolution::Open => json!({"state": OPEN}),
            Resolution::Accepted(task) => {
                json!({"state": ACCEPTED, "became": task.to_string()})
            }
            Resolution::Rejected(reason) => {
                json!({"state": REJECTED, "because": reason})
            }
        },
    );
    fenced::write(header, &proposal.why)
}

/// Return the proposal that a file holds.
pub fn read(text: &str) -> Result<Proposal> {
    let (header, why) = fenced::read(text)?;
    let resolution = header.fields("resolution")?;
    let proposal = Proposal {
        id: ProposalId::new(header.text("id")?)?,
        title: header.text("title")?.to_string(),
        author: RoleName::new(header.text("by")?)?,
        why,
        task: header.optional_text("about")?.map(TaskId::new).transpose()?,
        resolution: match resolution {
            None => Resolution::Open,
            Some(fields) => read_resolution(&fields)?,
        },
    };
    proposal.checked()
}

fn read_resolution(fields: &Fields) -> Result<Resolution> {
    match fields.text("state")? {
        OPEN => Ok(Resolution::Open),
        ACCEPTED => Ok(Resolution::Accepted(TaskId::new(fields.text("became")?)?)),
        REJECTED => Ok(Resolution::Rejected(fields.text("because")?.to_string())),
        word => fail(format!("'{word}' is not a known state of a proposal")),
    }
}
