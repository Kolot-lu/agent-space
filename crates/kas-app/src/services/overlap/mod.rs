//! Overlap detection across active tasks in a project.

mod live;
mod note;
mod service;

pub use service::{Overlap, OverlapService};
