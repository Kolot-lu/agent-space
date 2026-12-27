//! Command queue service: admission, output, progress, kill and notify.

mod admission;
mod cwd;
mod fair_order;
mod guard;
mod journal;
mod lane;
mod launch;
mod log_ops;
mod log_tap;
mod lost;
mod notify;
mod ops;
mod output_bytes;
mod queue;
mod run_task;
mod secrets;
mod service;
mod service_helpers;
mod start_process;
mod state;
mod stop;
mod temp;
mod types;
mod wait;
mod worktree_use;

pub use crate::ports::{CommandLimits, MemoryPolicy};
pub use admission::admit;
pub use guard::{GuardOutcome, GuardState, guard_decision};
pub use notify::result_prompt;
pub use service::CommandService;
pub use stop::StopAllCommands;
pub use types::{CommandDeps, CommandFilter, RunCommandRequest};
