//! Size bucket for a task estimate.

use crate::{Estimate, TaskSize};

/// Size bucket from a task estimate. No estimate stays out of every bucket.
///
/// `Hours(h)` maps to S when `h ≤ S.hours()`, M when `h ≤ M.hours()`, otherwise L.
#[must_use]
pub fn size_bucket(estimate: Option<Estimate>) -> Option<TaskSize> {
    match estimate {
        None => None,
        Some(Estimate::Size(size)) => Some(size),
        Some(Estimate::Hours(hours)) => Some(hours_bucket(hours)),
    }
}

fn hours_bucket(hours: f64) -> TaskSize {
    if hours <= TaskSize::S.hours() {
        TaskSize::S
    } else if hours <= TaskSize::M.hours() {
        TaskSize::M
    } else {
        TaskSize::L
    }
}
