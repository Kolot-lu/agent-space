//! Task review: branch snapshot, approve-and-merge, send back with comment.

pub(crate) mod approve;
mod close;
mod notes;
mod notify;
mod service;
mod types;

pub(crate) use notes::parse_send_back_body;
pub use service::ReviewService;
pub use types::{
    ApproveOutcome, OpenedPr, RepoFiles, RepoMerge, RepoReview, ReviewTarget, TaskReview,
};
