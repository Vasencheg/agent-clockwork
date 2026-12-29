//! Who acts: an agent in its role, or a person. Only an agent is bound by its role.

use std::fmt;

use crate::failure::{Failure, Result, fail};
use crate::git_action::GitAction;
use crate::names::RoleName;
use crate::role::{Role, RoleMap};

/// Who did something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Actor {
    Agent(RoleName),
    Person(String),
}

impl Actor {
    /// Refuse an agent whose role may not decide what work there is.
    pub fn check_may_plan(&self, roles: &RoleMap) -> Result<()> {
        match self.role(roles)? {
            Some(Role { name, plans: false, .. }) => fail(format!(
                "{name} does not plan, and only a planning role may do this. Report \
                 what is missing to the role that plans."
            )),
            _ => Ok(()),
        }
    }

    /// Refuse an agent whose role may not do that with git.
    pub fn check_may_use_git(&self, action: GitAction, roles: &RoleMap) -> Result<()> {
        match self.role(roles)? {
            Some(role) if !role.git_actions.contains(&action) => fail(format!(
                "{} may not run `git {}`. {}",
                role.name,
                action.as_text(),
                action.advice()
            )),
            _ => Ok(()),
        }
    }

    /// Return the role by which an agent is bound. A person has none.
    fn role<'a>(&self, roles: &'a RoleMap) -> Result<Option<&'a Role>> {
        let Actor::Agent(name) = self else {
            return Ok(None);
        };
        roles.get(name).map(Some).ok_or_else(|| {
            Failure::new(format!(
                "{name} is not a role on this board, so what it may do is unknown."
            ))
        })
    }
}

impl fmt::Display for Actor {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Actor::Agent(role) => write!(out, "{role}, an agent"),
            Actor::Person(name) => write!(out, "the person ({name})"),
        }
    }
}
