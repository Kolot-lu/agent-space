//! Per-repo merge queue: checks, steps, failures and entries.

mod check;
mod entry;
mod step;
#[cfg(test)]
mod tests;

pub(crate) use check::validate_merge_checks;
pub use check::{MAX_MERGE_CHECKS, MergeCheck};
pub use entry::{MAX_ADVANCE_ATTEMPTS, MergeEntry, NewMergeEntry, RestoreMergeEntry};
pub use step::{MergeFailure, MergeStep};
