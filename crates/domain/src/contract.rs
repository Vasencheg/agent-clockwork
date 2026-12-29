//! Contracts: what a task promises to others, and what was delivered. A name is unique
//! within its task, not on the board. What was delivered says how it was made, so that
//! a reader can check it.

use std::fmt;

use crate::failure::{Failure, Result, fail};
use crate::names::{ContractName, TaskId};

/// The built-in types of a contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scalar {
    String,
    Int,
    Bool,
    File,
    Dir,
    Url,
    Json,
    Verdict,
}

impl Scalar {
    const ALL: [Scalar; 8] = [
        Scalar::String,
        Scalar::Int,
        Scalar::Bool,
        Scalar::File,
        Scalar::Dir,
        Scalar::Url,
        Scalar::Json,
        Scalar::Verdict,
    ];

    /// Return the type of that name, or `None`.
    pub fn from_text(word: &str) -> Option<Scalar> {
        Scalar::ALL.into_iter().find(|kind| kind.as_text() == word)
    }

    /// Return the name of the type.
    pub fn as_text(self) -> &'static str {
        match self {
            Scalar::String => "string",
            Scalar::Int => "int",
            Scalar::Bool => "bool",
            Scalar::File => "file",
            Scalar::Dir => "dir",
            Scalar::Url => "url",
            Scalar::Json => "json",
            Scalar::Verdict => "verdict",
        }
    }
}

/// The type of a contract: one value, or a list of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContractType {
    pub item: Scalar,
    pub is_list: bool,
}

impl ContractType {
    /// Return the type written as `file` or `list[file]`.
    pub fn from_text(text: &str) -> Result<ContractType> {
        let listed = text.strip_prefix("list[").and_then(|rest| rest.strip_suffix(']'));
        let is_list = listed.is_some();
        let Some(item) = Scalar::from_text(listed.unwrap_or(text)) else {
            let problem = if text.is_empty() {
                "a contract needs a type, written as name:type".to_string()
            } else {
                format!("'{text}' is not a type of a contract")
            };
            let known = Scalar::ALL.map(Scalar::as_text).join(", ");
            return fail(format!("{problem}. Known: {known}, and list[...] of one."));
        };
        if is_list && item == Scalar::Verdict {
            return fail(
                "a list of verdicts is not a type of a contract. Promise one verdict \
                 for each check.",
            );
        }
        Ok(ContractType { item, is_list })
    }

    /// Return whether a value of the type names files or folders.
    pub fn names_path(self) -> bool {
        matches!(self.item, Scalar::File | Scalar::Dir)
    }
}

impl fmt::Display for ContractType {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        let item = self.item.as_text();
        if self.is_list { write!(out, "list[{item}]") } else { out.write_str(item) }
    }
}

/// What a path names on the disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    File,
    Folder,
}

/// How a delivered value was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvenanceKind {
    Code,
    Hand,
    Outside,
}

impl ProvenanceKind {
    pub const ALL: [ProvenanceKind; 3] =
        [ProvenanceKind::Code, ProvenanceKind::Hand, ProvenanceKind::Outside];

    /// Return the kind of that name, or `None`.
    pub fn from_text(word: &str) -> Option<ProvenanceKind> {
        ProvenanceKind::ALL.into_iter().find(|kind| kind.as_text() == word)
    }

    /// Return the word that names it.
    pub fn as_text(self) -> &'static str {
        match self {
            ProvenanceKind::Code => "code",
            ProvenanceKind::Hand => "hand",
            ProvenanceKind::Outside => "outside",
        }
    }
}

/// Where a delivered value came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Provenance {
    /// Made by code; the commit is the one that made it.
    Code { source: String, commit: String },
    /// Entered by the judgement of a person or an agent.
    Hand { source: String },
    /// From a vendor, a datasheet, a bench.
    Outside { source: String },
}

/// A value that was delivered, and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub value: String,
    pub provenance: Provenance,
}

impl Delivery {
    /// Return the delivery, or refuse one without a value or without its source.
    pub fn checked(self) -> Result<Delivery> {
        if self.value.trim().is_empty() {
            return fail("a delivered contract needs a value");
        }
        let (source, because) = match &self.provenance {
            Provenance::Code { commit, .. } if commit.trim().is_empty() => {
                return fail("a value made by code needs the commit that produced it");
            }
            Provenance::Code { source, .. } => {
                (source, "a value made by code needs its source")
            }
            Provenance::Hand { source } => {
                (source, "a value entered by hand needs its source")
            }
            Provenance::Outside { source } => {
                (source, "a value from outside needs its source")
            }
        };
        if source.trim().is_empty() {
            return fail(because);
        }
        Ok(self)
    }
}

/// One promise of a task, and what was delivered for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contract {
    pub name: ContractName,
    pub kind: ContractType,
    /// `None` while it is still owed, and again after it was withdrawn.
    pub delivery: Option<Delivery>,
}

impl Contract {
    /// Return the promise written as `name:type`.
    pub fn from_text(text: &str) -> Result<Contract> {
        let (name, kind) = text.split_once(':').unwrap_or((text, ""));
        Ok(Contract {
            name: ContractName::new(name)?,
            kind: ContractType::from_text(kind)?,
            delivery: None,
        })
    }

    /// Return whether this has been delivered.
    pub fn is_met(&self) -> bool {
        self.delivery.is_some()
    }

    /// Return whether this is a delivered verdict of `fail`.
    pub fn failed(&self) -> bool {
        let is_verdict = self.kind.item == Scalar::Verdict;
        match &self.delivery {
            Some(delivery) => is_verdict && delivery.value == "fail",
            None => false,
        }
    }
}

/// A contract of a certain task: `doo-1a2b.driver`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractRef {
    pub task: TaskId,
    pub name: ContractName,
}

impl ContractRef {
    /// Return the contract written as `doo-1a2b.driver`.
    pub fn from_text(text: &str) -> Result<ContractRef> {
        let parts = text.split_once('.').ok_or_else(|| {
            Failure::new(format!("expected task-id.contract, got '{text}'"))
        });
        let (task, name) = parts?;
        Ok(ContractRef { task: TaskId::new(task)?, name: ContractName::new(name)? })
    }
}

impl fmt::Display for ContractRef {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        write!(out, "{}.{}", self.task, self.name)
    }
}

/// What a task was given by another one when it was worked on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltOn {
    pub source: ContractRef,
    pub delivery: Delivery,
    /// How often the producer had been sent back by then, or `None` if not recorded.
    pub round: Option<u64>,
}

impl BuiltOn {
    /// Return whether the producer was not sent back since. A round that was not
    /// recorded counts as this one.
    pub fn is_of_round(&self, sent_back: u64) -> bool {
        self.round.is_none_or(|round| round == sent_back)
    }
}
