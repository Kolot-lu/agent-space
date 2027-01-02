//! Ports for the daemon self-update: release feed, installer, state file and settings.

use crate::AppResult;
use kas_domain::{AgentId, SessionId};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

/// A release archive offered for this host, already verified against the signed checksum list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseCandidate {
    /// Version string (`MAJOR.MINOR.PATCH`).
    pub version: String,
    /// Archive file name from the checksum list.
    pub name: String,
    /// Lower-case hex SHA-256 of the archive.
    pub sha256: String,
    /// Archive size in bytes.
    pub size: u64,
}

/// A downloaded, unpacked and smoke-tested binary waiting to be swapped in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedUpdate {
    /// Version the staged binary reports.
    pub version: String,
    /// Path of the staged binary (next to the running executable).
    pub path: PathBuf,
}

/// Download progress callback: `(done_bytes, total_bytes)`.
pub type DownloadProgress = Arc<dyn Fn(u64, u64) + Send + Sync>;

/// Source of release candidates and their downloads.
#[async_trait::async_trait]
pub trait ReleaseFeed: Send + Sync {
    /// Latest release for this host that is newer than `current`, if any.
    ///
    /// # Errors
    /// Network or parse failures as [`crate::AppError::Runtime`]; a bad signature or checksum
    /// list as [`crate::AppError::Validation`] (the release is untrusted).
    async fn latest_after(&self, current: &str) -> AppResult<Option<ReleaseCandidate>>;

    /// Downloads, verifies, unpacks and stages `candidate`, reporting progress.
    ///
    /// # Errors
    /// Hash, size, archive-content or smoke-test failures as [`crate::AppError::Runtime`];
    /// staged files are removed before returning an error.
    async fn download(
        &self,
        candidate: &ReleaseCandidate,
        progress: DownloadProgress,
    ) -> AppResult<StagedUpdate>;
}

/// Why a build cannot update itself, as a kind a screen can choose its words by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CannotInstall {
    /// A build from source, not a release.
    DevBuild,
    /// The folder of the program does not accept new files.
    ReadOnly,
    /// Updates are switched off for this instance.
    Disabled,
    /// Any other reason (no update key, shipped inside the app).
    Other,
}

/// A refusal to install: the kind, and the sentence shown to the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallRefusal {
    /// What sort of reason it is.
    pub kind: CannotInstall,
    /// The human-readable reason.
    pub reason: String,
}

impl InstallRefusal {
    /// A refusal of `kind` saying `reason`.
    #[must_use]
    pub fn new(kind: CannotInstall, reason: impl Into<String>) -> Self {
        Self {
            kind,
            reason: reason.into(),
        }
    }
}

/// Swaps the running executable and restarts the daemon.
#[async_trait::async_trait]
pub trait UpdateInstaller: Send + Sync {
    /// `Ok` when this build may update itself, otherwise why not.
    ///
    /// # Errors
    /// The kind and the human-readable reason (development build, read-only folder, no update
    /// key).
    fn can_install(&self) -> Result<(), InstallRefusal>;

    /// Replaces the executable with `staged`, keeping exactly one previous binary.
    ///
    /// # Errors
    /// Filesystem failures as [`crate::AppError::Runtime`].
    async fn swap(&self, staged: &StagedUpdate) -> AppResult<()>;

    /// Puts the previous binary back over the executable.
    ///
    /// # Errors
    /// Filesystem failures as [`crate::AppError::Runtime`].
    async fn rollback(&self) -> AppResult<()>;

    /// Deletes the downloaded archives and the staged binary after a confirmed update.
    ///
    /// # Errors
    /// Filesystem failures as [`crate::AppError::Runtime`].
    async fn cleanup(&self) -> AppResult<()>;

    /// Restarts the daemon (exit code for supervisors, or re-exec). Called after a graceful
    /// stop has been requested.
    ///
    /// # Errors
    /// Spawn failures as [`crate::AppError::Runtime`].
    async fn restart(&self) -> AppResult<()>;
}

/// Where an update attempt stands in `update-state.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordPhase {
    /// The new binary is installed but not yet confirmed healthy.
    Applying,
    /// The new binary ran healthy; terminal.
    Confirmed,
    /// The previous binary was restored; terminal.
    RolledBack,
}

/// One agent to resume after the restart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumeEntry {
    /// Agent to resume.
    pub agent_id: AgentId,
    /// Provider session to continue.
    pub session_id: SessionId,
}

/// Current `update-state.json` format version.
pub const RECORD_FORMAT: u32 = 1;

/// The `update-state.json` record (see the self-update contract).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateRecord {
    /// File format version ([`RECORD_FORMAT`]).
    pub format: u32,
    /// Version before the update.
    pub from: String,
    /// Version being installed.
    pub to: String,
    /// Attempt state.
    pub phase: RecordPhase,
    /// Start attempts of the new binary so far.
    pub attempts: u32,
    /// Name of the `before-update` backup.
    pub backup: String,
    /// Agents to resume after the restart.
    pub resume: Vec<ResumeEntry>,
    /// Unix seconds when the apply started.
    pub started_at: i64,
    /// Why the update was rolled back, when it was.
    pub reason: Option<String>,
}

/// Reads and writes `update-state.json` (atomic writes; readable before the store opens).
#[async_trait::async_trait]
pub trait UpdateStateFile: Send + Sync {
    /// The stored record, or `None` when there is no file.
    ///
    /// # Errors
    /// Read or parse failures as [`crate::AppError::Runtime`].
    async fn load(&self) -> AppResult<Option<UpdateRecord>>;

    /// Atomically replaces the record.
    ///
    /// # Errors
    /// Write failures as [`crate::AppError::Runtime`].
    async fn save(&self, record: &UpdateRecord) -> AppResult<()>;

    /// Deletes the record; a missing file is not an error.
    ///
    /// # Errors
    /// Write failures as [`crate::AppError::Runtime`].
    async fn clear(&self) -> AppResult<()>;
}

/// How an available update gets installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InstallMode {
    /// Only on an explicit apply.
    Manual,
    /// Once no agent has been busy for two minutes.
    #[default]
    WhenIdle,
}

/// User-facing update settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateSettings {
    /// Check for updates automatically.
    pub check: bool,
    /// Install mode.
    pub install: InstallMode,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            check: true,
            install: InstallMode::WhenIdle,
        }
    }
}

/// Everything persisted in the single `update_settings` row.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StoredUpdate {
    /// Check and install preferences.
    pub settings: UpdateSettings,
    /// Version the user (or a rollback) excluded from offers.
    pub skipped_version: Option<String>,
    /// Unix seconds of the last completed check.
    pub last_check_at: Option<i64>,
}

/// Persists [`StoredUpdate`].
#[async_trait::async_trait]
pub trait UpdateSettingsStore: Send + Sync {
    /// Loads the row; defaults when it does not exist yet.
    ///
    /// # Errors
    /// Storage failures as [`crate::AppError::Storage`].
    async fn load(&self) -> AppResult<StoredUpdate>;

    /// Upserts the row.
    ///
    /// # Errors
    /// Storage failures as [`crate::AppError::Storage`].
    async fn save(&self, stored: &StoredUpdate) -> AppResult<()>;
}
