//! Questions that a task waits to have answered, and who is asked. A question does not
//! change the stage of its task.

use std::fmt;

use crate::actor::Actor;
use crate::failure::{Result, fail};
use crate::names::{BranchName, RoleName};

/// How much of a commit is shown.
const SHORT_COMMIT_LENGTH: usize = 7;

/// Who is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Audience {
    Role(RoleName),
    Person,
}

/// What the person is asked to agree to: one commit of a branch, into `base`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeRequest {
    pub branch: BranchName,
    pub commit: String,
    pub base: BranchName,
}

impl fmt::Display for MergeRequest {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        let commit: String = self.commit.chars().take(SHORT_COMMIT_LENGTH).collect();
        write!(out, "{} at {commit} into {}", self.branch, self.base)
    }
}

/// What was answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    /// `None` if not recorded.
    pub author: Option<Actor>,
    /// The decision, where a merge was asked for.
    pub is_agreed: bool,
}

/// A question, and its answer once there is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub text: String,
    pub audience: Audience,
    /// Set where the person is asked to agree to a merge.
    pub merge: Option<MergeRequest>,
    pub answer: Option<Answer>,
}

impl Question {
    /// Return the question, or refuse one that asks or answers nothing.
    pub fn checked(self) -> Result<Question> {
        if self.text.trim().is_empty() {
            return fail("a question needs a text");
        }
        if self.answer.as_ref().is_some_and(|answer| answer.text.trim().is_empty()) {
            return fail("an answer says something");
        }
        Ok(self)
    }

    /// Return the first line of a question: what is asked, before the details.
    pub fn headline(text: &str) -> &str {
        text.trim().lines().next().unwrap_or_default().trim()
    }
}

impl Answer {
    /// Return who answered, as text.
    pub fn author_text(&self) -> String {
        match &self.author {
            Some(actor) => actor.to_string(),
            None => "an unknown author".to_string(),
        }
    }
}
