//! Port for SQLite backup files under `<data>/backups/`.

use crate::AppResult;
use std::path::Path;

/// Why a backup file was created.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

impl BackupReason {
    /// Wire / file-name token for this reason.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Manual => "manual",
            Self::BeforeMigration => "before-migration",
            Self::BeforeRestore => "before-restore",
            Self::BeforeUpdate => "before-update",
        }
    }

    /// Parses a file-name reason token.
    #[must_use]
    pub fn parse(token: &str) -> Option<Self> {
        match token {
            "daily" => Some(Self::Daily),
            "manual" => Some(Self::Manual),
            "before-migration" => Some(Self::BeforeMigration),
            "before-restore" => Some(Self::BeforeRestore),
            "before-update" => Some(Self::BeforeUpdate),
            _ => None,
        }
    }
}

/// One backup file entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupInfo {
    /// Exact file name (no path).
    pub name: String,
    /// Creation reason.
    pub reason: BackupReason,
    /// Creation time as Unix seconds (UTC), parsed from the name.
    pub created_at: i64,
    /// File size in bytes.
    pub size_bytes: u64,
    /// Schema version embedded in the name.
    pub schema_version: u32,
    /// True when `schema_version` is ≤ the current app schema.
    pub compatible: bool,
}

/// Listing payload for the Data settings screen and CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupList {
    /// Backups, newest first.
    pub items: Vec<BackupInfo>,
    /// Absolute data directory path.
    pub data_dir: String,
    /// Size of the live `kas.db` in bytes (0 when missing).
    pub db_size_bytes: u64,
    /// How many daily backups to keep.
    pub keep_daily: u32,
}

/// Result of staging a restore (daemon must restart to apply).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreOutcome {
    /// Always true after a successful stage.
    pub restart_required: bool,
}

/// Filesystem + SQLite adapter for backup create / list / delete / stage-restore.
#[async_trait::async_trait]
pub trait BackupStore: Send + Sync {
    /// Creates a backup with the given reason via `VACUUM INTO`.
    async fn create(&self, reason: BackupReason) -> AppResult<BackupInfo>;

    /// Lists backup files (newest first). Ignores non-matching names.
    async fn list(&self) -> AppResult<Vec<BackupInfo>>;

    /// Deletes one backup by exact file name.
    async fn delete(&self, name: &str) -> AppResult<()>;

    /// Copies a backup to `<data>/restore-pending.db` (via `.part` + rename).
    async fn stage_restore(&self, name: &str) -> AppResult<()>;

    /// Absolute data directory.
    fn data_dir(&self) -> &Path;

    /// Absolute path of the live database file.
    fn db_path(&self) -> &Path;
}
