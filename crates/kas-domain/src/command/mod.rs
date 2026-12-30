//! Command runs: classification, status machine and aggregate.

mod classify;
pub mod digest;
mod run;
mod status;

pub use classify::{CommandClass, classify_command};
pub use digest::{
    CommandDigest, DIGEST_BUDGET, ERROR_PATTERNS, build_digest, line_matches_error, render_digest,
    truncate_bytes,
};
pub use run::{CommandRun, MAX_DESCRIPTION_CHARS};
pub use status::{
    CommandOrigin, CommandProgress, CommandStatus, CommandStep, Killer, QueueReason, WaitMode,
    killer_label,
};

pub use crate::ids::CommandId;
