//! Overlap DTOs.

use kas_app::Overlap as AppOverlap;
use kas_protocol::{Overlap, TaskId};

/// Maps an application overlap pair to the wire DTO.
#[must_use]
pub(crate) fn overlap(item: &AppOverlap) -> Overlap {
    Overlap {
        task_a: TaskId::new(item.task_a.to_string()),
        task_b: TaskId::new(item.task_b.to_string()),
        paths: item.paths.clone(),
    }
}
