//! A project that moved to another connected device.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// What a move does to a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveMode {
    /// The project lives on the target afterwards; the source keeps a read-only copy.
    Move,
    /// A separate project with new ids on the target; both stay active.
    Copy,
    /// A moved project returns and replaces the read-only copy on its old device.
    MoveBack,
}

/// Marks a project that moved to another device. While set, the project is read-only here:
/// only reads, removing the project and the export of a Move back are allowed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectMoved {
    /// Device id from the app's device registry.
    pub device_id: String,
    /// Device name shown to the user.
    pub device_name: String,
    /// When the move finished.
    pub at: OffsetDateTime,
}
