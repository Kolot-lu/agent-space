//! Queued-approve DTOs on the wire.

use crate::ids::RepoId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One repository queued for merge under the queued approve outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct QueuedRepoDto {
    /// Repository id.
    pub repo: RepoId,
    /// Repository display name.
    pub repo_name: String,
    /// 1-based place in that repo's queue.
    pub position: u32,
}
