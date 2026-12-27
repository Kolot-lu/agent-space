//! Merge-queue git mechanics: candidate commit, scratch checkout, target advance.

mod advance;
mod candidate;
mod scratch;

pub(super) use advance::advance_target;
pub(super) use candidate::{merge_candidate, ready_candidate};
pub(super) use scratch::checkout_scratch;
