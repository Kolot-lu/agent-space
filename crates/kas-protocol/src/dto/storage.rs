//! Project storage report, item tree and cleanup payloads on the wire.

use crate::ids::{AgentId, ProjectId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Kind of accounted path under the zone (or a project's legacy worktree folder).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum StorageItemKind {
    /// Git worktree checkout.
    Worktree,
    /// Rebuildable cache directory inside a worktree.
    Cache,
    /// Agent temp directory (`tmp/<agent>`).
    Temp,
    /// Saved command output (`artifacts/<command-id>`).
    Artifact,
    /// Anything else KAS owns in the zone.
    Other,
}

/// Why a [`StorageClass::Keep`] item is retained.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum KeepReason {
    /// An agent still uses this worktree.
    AgentAttached,
    /// Worktree has uncommitted or untracked changes.
    Uncommitted,
    /// Branch has commits not reachable from the default branch or upstream.
    Unmerged,
    /// Temp directory of a running agent.
    InUse,
    /// Artifact is younger than 7 days and its agent still exists.
    Recent,
}

/// Cleanup class of a storage item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StorageClass {
    /// Safe to delete at any time.
    Free,
    /// Clean, merged and unattached; removed automatically 24 h after `since`.
    Auto {
        /// Instant the item first became [`Self::Auto`] (Unix millis).
        since: UnixMillis,
    },
    /// Must not be removed automatically.
    Keep {
        /// Why the item is kept.
        reason: KeepReason,
    },
}

/// One accounted path in a [`StorageReport`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StorageItem {
    /// Stable item id (string UUID).
    pub id: String,
    /// Owning project.
    pub project_id: ProjectId,
    /// Item kind.
    pub kind: StorageItemKind,
    /// Path relative to the zone root, `/` separators.
    pub rel_path: String,
    /// Allocated size including children.
    pub bytes: u64,
    /// Cleanup class.
    pub class: StorageClass,
    /// Agent that owns this path, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub agent: Option<AgentId>,
    /// Agent that asked the user to remove this Keep item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub approval_requested_by: Option<AgentId>,
    /// Last modification time (Unix millis).
    pub modified_at: UnixMillis,
    /// Nested cache directories of a worktree.
    pub children: Vec<StorageItem>,
}

/// Free-space severity of the volume that holds a project's zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DiskLevel {
    /// Above the warn line.
    Ok,
    /// Below the warn line; the UI shows a banner.
    Warn,
    /// Below the pause line; new worktrees and heavy commands wait.
    Pause,
}

/// Last sampled free-space state of a project's volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StorageDisk {
    /// Current warn/pause level (with hysteresis).
    pub level: DiskLevel,
    /// Free space as a percent of the volume, `0..=100`.
    pub free_percent: u8,
    /// Free bytes the volume needs before it leaves `level`; `0` when `level` is `ok`.
    pub needed_bytes: u64,
}

/// Last Dedicated-profile pause cleanup that freed space for this project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AutoCleanup {
    /// When the cleanup finished (Unix millis).
    pub at: UnixMillis,
    /// Bytes freed for this project.
    pub freed_bytes: u64,
}

/// Build output of agent worktrees and the device budget it is kept within.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BuildOutput {
    /// Build output of this project's agent worktrees.
    pub bytes: u64,
    /// Build output of every project's agent worktrees.
    pub device_bytes: u64,
    /// The budget for `device_bytes`.
    pub budget_bytes: u64,
    /// The user has not set a budget of their own.
    pub budget_is_default: bool,
    /// The last time build output of this project was freed to keep the budget (lost on restart).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_freed: Option<AutoCleanup>,
}

/// Cached accounting snapshot for one project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StorageReport {
    /// Project this report belongs to.
    pub project_id: ProjectId,
    /// Resolved zone root (absolute path).
    pub root: String,
    /// Sum of top-level item sizes.
    pub total_bytes: u64,
    /// Bytes classified [`StorageClass::Free`].
    pub free_bytes: u64,
    /// Bytes classified [`StorageClass::Auto`].
    pub auto_bytes: u64,
    /// Bytes classified [`StorageClass::Keep`].
    pub keep_bytes: u64,
    /// Top-level items (worktree caches are nested).
    pub items: Vec<StorageItem>,
    /// When the last completed scan finished, or the request time for a scanning report.
    pub scanned_at: UnixMillis,
    /// Free bytes on the zone volume.
    pub volume_free_bytes: u64,
    /// Total bytes on the zone volume.
    pub volume_total_bytes: u64,
    /// A scan is running or has never completed.
    pub scanning: bool,
    /// Volume free-space banner for this project.
    pub disk: StorageDisk,
    /// Build output of agent worktrees against the device budget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub build_output: Option<BuildOutput>,
    /// Last Dedicated pause cleanup that freed space, if any (lost on restart).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_auto_cleanup: Option<AutoCleanup>,
}

/// Bulk cleanup selector on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CleanupAll {
    /// Every free item.
    AllFree,
    /// Every free and auto item.
    AllFreeAndAuto,
}

/// What the UI asks storage cleanup to remove.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(untagged)]
pub enum CleanupRequest {
    /// One named item.
    Item {
        /// Storage item id.
        item: String,
    },
    /// `"all_free"` or `"all_free_and_auto"`.
    All(CleanupAll),
}

/// Item left in place, with the keep reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct KeptItem {
    /// Storage item id.
    pub id: String,
    /// Why the item was kept.
    pub reason: KeepReason,
}

/// Result of a cleanup pass.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CleanupOutcome {
    /// Items that were removed.
    pub removed: Vec<String>,
    /// Bytes freed by those removals.
    pub freed_bytes: u64,
    /// Items left in place, with the keep reason.
    pub kept: Vec<KeptItem>,
    /// Keep items waiting for the user.
    pub needs_approval: Vec<String>,
}
