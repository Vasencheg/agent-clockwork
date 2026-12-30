//! Roles that a folder or a repository offers, before the person takes them onto a board.
//! The files are found in `adapters/src/role_offers.rs`, and what is taken is decided in
//! `operations/src/role.rs`.

use crate::names::RoleName;
use crate::role::Role;

/// The file of a role that is not on the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleOffer {
    pub role: Role,
    /// The whole file, as it is written to the board.
    pub text: String,
    /// The folder of the file, seen from where the roles were looked for. It is empty for
    /// that folder itself.
    pub folder: String,
}

/// Which roles a board takes of those that are offered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoleInstallation {
    pub taken: Vec<RoleOffer>,
    /// Roles that the board has already, exactly like this.
    pub unchanged: Vec<RoleName>,
    /// What the taken roles name and was not found, or what else the person should know.
    pub warnings: Vec<String>,
}
