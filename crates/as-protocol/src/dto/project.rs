//! Project DTO on the wire.

use crate::ids::{ProjectId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Project as sent to and from the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Project {
    /// Project id.
    pub id: ProjectId,
    /// Display name.
    pub name: String,
    /// Creation time as Unix milliseconds.
    pub created_at: UnixMillis,
}
