//! Per-repo merge queue: enqueue approved work, run checks, advance the target.

mod checks;
mod hook;
mod ops;
mod outcome;
mod persist;
mod service;
mod worker;

pub use service::{MergeQueueService, QueuedRepo};
