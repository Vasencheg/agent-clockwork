//! What a command asks and what it changes. The answers are plain values; how they look
//! is not decided here.

pub mod actions;
mod aftermath;
pub mod agent_launcher;
pub mod agent_monitor;
pub mod agent_programs;
mod agent_updates;
mod bookkeeping;
pub mod branch_checker;
mod branch_cleaner;
mod branch_work;
pub mod command_hook;
mod conversation_choice;
pub mod decisions;
pub mod fault_notices;
mod folder_allocator;
pub mod folders;
mod handover_files;
pub mod library;
mod live_state;
mod machine;
mod merge_request;
pub mod motor;
pub mod new_board;
pub mod notifier;
mod orphaned_agents;
pub mod overview;
mod planner_restarter;
pub mod prompt_sources;
pub mod proposals;
pub mod resources;
pub mod room_keeper;
pub mod round;
pub mod session_hook;
pub mod start_queue;
pub mod task_details;
pub mod task_diff;
mod task_starter;

/// How often a change is tried to be saved while other commands change the board.
const ATTEMPTS: usize = 5;
