//! Roles: what an agent is there for, and which skills and documents it is given.
//!
//! No role is named in the source. They are files: some come with the engine, and a board
//! can add its own or replace one.

use std::collections::{BTreeMap, BTreeSet};

use crate::failure::{Result, fail};
use crate::git_action::GitAction;
use crate::names::{DocumentName, PromptName, RoleName, SkillName};
use crate::prompt::Templates;

/// One role, as its file describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Role {
    pub name: RoleName,
    /// The skill that says in which order the role works.
    pub flow: Option<SkillName>,
    pub skills: BTreeSet<SkillName>,
    pub documents: BTreeSet<DocumentName>,
    /// What it may do with git.
    pub git_actions: BTreeSet<GitAction>,
    /// Whether it decides what work there is.
    pub plans: bool,
    /// What the file says beneath its fields.
    pub instructions: String,
    /// The template of its prompt, or `None` for the one of all roles.
    pub prompt: Option<PromptName>,
    /// What it does, in one line, for choosing a role. Empty if it is not written.
    pub description: String,
}

/// All roles of a board.
pub type RoleMap = BTreeMap<RoleName, Role>;

/// Where a role comes from. One of the board goes before one of the engine with the same
/// name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoleSource {
    Engine,
    Board,
}

/// What the names of the skills and documents of the engine begin with. No others may
/// begin so. That is how it is known whether a missing one is a fault: the engine knows
/// all of its own, and those of the person can be where it does not look.
pub const ENGINE_PREFIX: &str = "cwk-";

/// What is wrong with the file of a role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleCheck {
    pub role: RoleName,
    /// Why the role cannot work with this version of the engine.
    pub faults: Vec<String>,
    /// What it names and was not found, and may exist all the same.
    pub warnings: Vec<String>,
}

impl RoleCheck {
    /// Refuse a role that cannot work.
    pub fn check_usable(&self) -> Result<()> {
        if self.faults.is_empty() {
            return Ok(());
        }
        fail(format!(
            "the file of the role {} is wrong: {}. Correct it before the role gets \
             work.",
            self.role,
            self.faults.join("; ")
        ))
    }

    /// Add the names under a field of the file that are not among the known ones.
    fn add_missing(
        &mut self,
        field: &str,
        names: impl Iterator<Item = String>,
        known: &BTreeSet<String>,
    ) {
        let missing = names.filter(|name| !known.contains(name));
        let (of_engine, others): (Vec<String>, Vec<String>) =
            missing.partition(|name| name.starts_with(ENGINE_PREFIX));
        if !of_engine.is_empty() {
            self.faults.push(format!(
                "`{field}` names {}, which this version of the engine does not have",
                of_engine.join(", ")
            ));
        }
        self.warnings.extend(others.into_iter().map(|name| {
            let own_name = format!("{ENGINE_PREFIX}{name}");
            let advice = if known.contains(&own_name) {
                format!(" The engine has {own_name}.")
            } else {
                String::new()
            };
            format!("`{field}` of {} names {name}, not found.{advice}", self.role)
        }));
    }
}

impl Role {
    /// Return all skills of the role, that of its workflow too.
    pub fn procedures(&self) -> BTreeSet<SkillName> {
        self.skills.iter().chain(&self.flow).cloned().collect()
    }

    /// Say what is wrong with the role: that it has no flow, or names what is not there.
    /// `skills`, `documents` and `templates` are those that were found.
    pub fn check(
        &self,
        skills: &BTreeSet<SkillName>,
        documents: &BTreeSet<DocumentName>,
        templates: &Templates,
    ) -> RoleCheck {
        let name = self.name.clone();
        let mut check = RoleCheck { role: name, faults: vec![], warnings: vec![] };
        if self.flow.is_none() {
            check.faults.push("it names no `flow`".to_string());
        }
        // Neither a person nor an agent can read the role without its template.
        if let Some(prompt) = &self.prompt
            && !templates.contains_key(&prompt.to_string())
        {
            check.faults.push(format!("`prompt` names {prompt}, which does not exist"));
        }
        let known = skills.iter().map(ToString::to_string).collect();
        check.add_missing("flow", self.flow.iter().map(ToString::to_string), &known);
        let names = self.skills.iter().map(ToString::to_string);
        check.add_missing("skills", names, &known);
        let known = documents.iter().map(ToString::to_string).collect();
        let names = self.documents.iter().map(ToString::to_string);
        check.add_missing("documents", names, &known);
        check
    }
}
