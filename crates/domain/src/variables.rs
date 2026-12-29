//! The names of the variables by which an agent knows what it works on. They are set
//! when it is started, and its program keeps them as long as it runs.

pub const BOARD: &str = "CWK_BOARD";
pub const ROLE: &str = "CWK_ROLE";
pub const TASK: &str = "CWK_TASK_ID";
pub const ROOM: &str = "CWK_ROOM";
/// The digest of the rules in the prompt that the agent was given.
pub const RULES: &str = "CWK_RULES";
/// The folder of the machine, if there is one.
pub const MACHINE: &str = "CWK_MACHINE";
