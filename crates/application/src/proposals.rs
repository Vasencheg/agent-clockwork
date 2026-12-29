//! The proposals of a board, for `cwk proposal list` and `cwk proposal show`. Filing
//! and deciding them is in `actions.rs`.

use std::path::Path;

use cwk_adapters::store;
use cwk_domain::failure::Result;
use cwk_domain::names::ProposalId;
use cwk_domain::proposal::{Proposal, ProposalMap};
use cwk_operations::proposal;

/// Return all proposals.
pub fn all(root: &Path) -> Result<ProposalMap> {
    store::proposals(root)
}

/// Return one proposal, or the refusal for an ID that is not on the board.
pub fn find(root: &Path, id: &ProposalId) -> Result<Proposal> {
    proposal::find(id, &all(root)?).cloned()
}
