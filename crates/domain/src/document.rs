//! Documents that a role opens when it needs an exact rule. A prompt names them by
//! title and place, and does not hold their text.

use std::collections::BTreeMap;

use crate::names::DocumentName;

/// What a prompt says about a document, instead of repeating what is in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub title: String,
    /// Where an agent can read it.
    pub location: String,
}

/// All documents that a role can be given.
pub type DocumentMap = BTreeMap<DocumentName, Document>;
