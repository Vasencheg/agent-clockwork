//! What the engine knows about work: tasks, the contracts between them, and the rules.
//!
//! Nothing here reads a file, asks git or looks at a clock. The layers above do that
//! and give the values in, so every rule can be tested with a few lines.

pub mod actor;
pub mod agent_status;
pub mod archive;
pub mod board;
pub mod branch;
pub mod branch_blocker;
pub mod call;
pub mod change;
pub mod contract;
pub mod conversation;
pub mod current_setting;
pub mod digest;
pub mod document;
pub mod event;
pub mod failure;
pub mod git_action;
pub mod goal;
pub mod handoff;
pub mod merge;
pub mod motor;
pub mod names;
pub mod note;
pub mod pause;
pub mod prompt;
pub mod proposal;
pub mod question;
pub mod queue_order;
pub mod readiness;
pub mod resource;
pub mod role;
pub mod role_offer;
pub mod room;
pub mod setup;
pub mod stage;
pub mod start_plan;
pub mod task;
pub mod task_change;
pub mod task_status;
pub mod told_calls;
pub mod variables;
pub mod worktree;
