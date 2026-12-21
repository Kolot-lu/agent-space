//! Optional reviewer agent for completed tasks.

mod deliver;
mod listen;
mod policy;
mod prompt;
mod service;
mod spawn;

pub use service::{ReviewSubmit, ReviewerService};
pub(crate) const REVIEWER_ROLE: &str = "reviewer";
pub(crate) const REVIEW_WAIT_LINE: &str =
    "Reviewer is checking this task; wait for its findings before approving.";
