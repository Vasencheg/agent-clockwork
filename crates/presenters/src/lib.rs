//! How the answers look in a terminal: words, colours, frames and tables.
//!
//! `text`, `table`, `block` and `markdown` lay out lines and know nothing of tasks. The
//! others say what a board, a call or a task looks like.

pub mod agent;
pub mod block;
pub mod board;
pub mod calls;
pub mod change;
pub mod decision;
pub mod help;
pub mod ipc;
pub mod knowledge;
pub mod markdown;
pub mod motor;
pub mod page;
pub mod proposals;
pub mod refusal;
pub mod resources;
pub mod role;
pub mod settings;
pub mod table;
pub mod task;
pub mod text;
pub mod theme;
