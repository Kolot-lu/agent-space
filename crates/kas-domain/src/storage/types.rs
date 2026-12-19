//! Storage item, report, cleanup and mark types.

use crate::{AgentId, ProjectId};
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::path::PathBuf;
use std::str::FromStr;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::DomainError;

/// Stable id of one storage item: UUID v5 of `project id + relative path`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StorageItemId(Uuid);

impl StorageItemId {
    /// Builds the stable id for `project` and a zone-relative path (`/` separators).
    #[must_use]
    pub fn from_project_path(project: ProjectId, rel_path: &str) -> Self {
        Self(Uuid::from_u128(stable_hash(project, rel_path)))
    }

    /// Wraps an existing UUID without validation.
    #[must_use]
    pub const fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    /// Inner UUID.
    #[must_use]
    pub const fn as_uuid(&self) -> Uuid {
        self.0
    }
}

/// 128-bit FNV-1a of the project id bytes and the relative path.
fn stable_hash(project: ProjectId, rel_path: &str) -> u128 {
    const OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
    let mut hash = OFFSET;
    for byte in project
        .as_uuid()
        .as_bytes()
        .iter()
        .chain(rel_path.as_bytes())
    {
        hash ^= u128::from(*byte);
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}

impl Display for StorageItemId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&self.0, f)
    }
}

impl FromStr for StorageItemId {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match Uuid::parse_str(s) {
            Ok(uuid) => Ok(Self::from_uuid(uuid)),
            Err(_) => Err(DomainError::Invalid {
                field: "StorageItemId",
                reason: "expected a hyphenated UUID",
            }),
        }
    }
}

/// Cleanup class of a storage item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StorageClass {
    /// Safe to delete at any time.
    Free,
    /// Clean, merged and unattached; removed automatically 24 h after `since`.
    Auto {
        /// Instant the item first became [`Self::Auto`].
        since: OffsetDateTime,
    },
    /// Must not be removed automatically.
    Keep {
        /// Why the item is kept.
        reason: KeepReason,
    },
}

/// Why a [`StorageClass::Keep`] item is retained.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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

/// Kind of accounted path under the zone (or a project's legacy worktree folder).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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

/// One accounted path in a [`StorageReport`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageItem {
    /// Stable id.
    pub id: StorageItemId,
    /// Owning project.
    pub project: ProjectId,
    /// Item kind.
    pub kind: StorageItemKind,
    /// Path relative to the zone root, `/` separators. Legacy worktrees use `legacy/<agent>/<repo>`.
    pub rel_path: String,
    /// Allocated size including children.
    pub bytes: u64,
    /// Cleanup class.
    pub class: StorageClass,
    /// Agent that owns this path, when known.
    pub agent: Option<AgentId>,
    /// Agent that asked the user to remove this Keep item.
    pub approval_requested_by: Option<AgentId>,
    /// Last modification time of the path.
    pub modified_at: OffsetDateTime,
    /// Nested cache directories of a worktree.
    pub children: Vec<StorageItem>,
}

/// Cached accounting snapshot for one project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageReport {
    /// Project this report belongs to.
    pub project: ProjectId,
    /// Resolved zone root.
    pub root: PathBuf,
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
    /// When the last completed scan finished, or the request time for an empty scanning report.
    pub scanned_at: OffsetDateTime,
    /// Free bytes on the zone volume.
    pub volume_free_bytes: u64,
    /// Total bytes on the zone volume.
    pub volume_total_bytes: u64,
    /// A scan is running or has never completed.
    pub scanning: bool,
}

impl StorageReport {
    /// Empty report used when a project has never been scanned.
    #[must_use]
    pub fn scanning(project: ProjectId, root: PathBuf, at: OffsetDateTime) -> Self {
        Self {
            project,
            root,
            total_bytes: 0,
            free_bytes: 0,
            auto_bytes: 0,
            keep_bytes: 0,
            items: Vec::new(),
            scanned_at: at,
            volume_free_bytes: 0,
            volume_total_bytes: 0,
            scanning: true,
        }
    }
}

/// What callers ask storage cleanup to remove. Defined here so ports stay domain-typed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CleanupRequest {
    /// One named item.
    Item(StorageItemId),
    /// Every [`StorageClass::Free`] item.
    AllFree,
    /// Every [`StorageClass::Free`] and [`StorageClass::Auto`] item.
    AllFreeAndAuto,
}

/// Result of a cleanup pass.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CleanupOutcome {
    /// Items that were removed.
    pub removed: Vec<StorageItemId>,
    /// Bytes freed by those removals.
    pub freed_bytes: u64,
    /// Items left in place, with the keep reason.
    pub kept: Vec<(StorageItemId, KeepReason)>,
    /// Keep items an agent asked to remove; waiting for the user.
    pub needs_approval: Vec<StorageItemId>,
}

/// Who requested cleanup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Actor {
    /// The person using the app (also used for the automatic job).
    User,
    /// An agent in the project.
    Agent(AgentId),
}

/// Persisted Auto timer and approval request for one zone-relative path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageMark {
    /// Path relative to the zone root.
    pub rel_path: String,
    /// When the item first became [`StorageClass::Auto`], if it still is.
    pub auto_since: Option<OffsetDateTime>,
    /// Agent that asked to remove a Keep item.
    pub approval_requested_by: Option<AgentId>,
}
