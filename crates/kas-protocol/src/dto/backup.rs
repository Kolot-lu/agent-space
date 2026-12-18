//! Backup / restore DTOs on the wire.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Why a backup file was created.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BackupReason {
    /// Rolling daily snapshot.
    Daily,
    /// User- or UI-requested snapshot.
    Manual,
    /// Taken immediately before a schema migration.
    BeforeMigration,
    /// Taken immediately before applying a staged restore.
    BeforeRestore,
    /// Taken immediately before an app self-update.
    BeforeUpdate,
}

/// One backup file entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BackupInfo {
    /// Exact file name (no path).
    pub name: String,
    /// Creation reason.
    pub reason: BackupReason,
    /// Creation time as Unix seconds (UTC).
    pub created_at: i64,
    /// File size in bytes.
    pub size_bytes: u64,
    /// Schema version embedded in the name.
    pub schema_version: u32,
    /// True when `schema_version` is ≤ the current app schema.
    pub compatible: bool,
}

/// Listing payload for the Data settings screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BackupList {
    /// Backups, newest first.
    pub items: Vec<BackupInfo>,
    /// Absolute data directory path.
    pub data_dir: String,
    /// Size of the live database in bytes.
    pub db_size_bytes: u64,
    /// How many daily backups to keep.
    pub keep_daily: u32,
}

/// Result of staging a restore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RestoreOutcome {
    /// Always true after a successful stage.
    pub restart_required: bool,
}
