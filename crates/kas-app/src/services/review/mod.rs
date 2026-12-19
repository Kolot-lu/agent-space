//! Task review: branch snapshot, approve-and-merge, send back with comment.

mod notes;
mod service;
mod types;

pub use service::ReviewService;
pub use types::{ApproveOutcome, ReviewTarget, TaskReview};
