//! Folder browsing DTOs for choosing a project folder on a remote device.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One sub-folder in a [`CommandOutput::DirListing`](crate::CommandOutput::DirListing).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DirEntryDto {
    /// Folder name.
    pub name: String,
    /// Absolute path on the daemon's machine (text only; never a path on the app's machine).
    pub path: String,
    /// Whether the folder holds a git repository.
    pub is_git: bool,
}
