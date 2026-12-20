//! Overlap DTOs on the wire.

use crate::ids::TaskId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One overlapping pair of active tasks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Overlap {
    /// Lower task id of the pair.
    pub task_a: TaskId,
    /// Higher task id of the pair.
    pub task_b: TaskId,
    /// Shared paths, sorted and unique.
    pub paths: Vec<String>,
}
