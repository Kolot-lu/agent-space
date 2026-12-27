//! SQLite persistence: repository ports and schema migrations. All SQL stays here.
//! Other crates call through ports and never issue queries or hold connection types.

mod archive;
mod backup;
mod codec;
mod db;
mod error;
mod event_log;
mod migrations;
mod orphan_vectors;
mod repos;
mod restore;
mod vec_ext;

pub use archive::{ArchiveReader, ArchiveRestorer, ArchiveScrubber, ArchiveWriter, Upgrader};
pub use backup::{
    BackupNameParts, OfflineBackupStore, RESTORE_PENDING, SqliteBackupStore, backup_path,
    backups_dir, format_backup_name, validate_backup_name, write_via_part,
};
pub use error::StoreError;
pub use event_log::SqliteEventLog;
pub use migrations::{LATEST, SCHEMA_VERSION, version_sql};
pub use repos::{
    SqliteAccountUsageRepo, SqliteAgentRepo, SqliteAttachmentRepo, SqliteAutonomyRepo,
    SqliteChangesetRepo, SqliteCodeMapRepo, SqliteCommandHistoryRepo, SqliteCommandJournalRepo,
    SqliteContextSnapshotRepo, SqliteFeedRepo, SqliteForgeLinkRepo, SqliteIdentityUndoRepo,
    SqliteLimitTimerRepo, SqliteMemoryRepo, SqliteMergeQueueRepo, SqliteMessageRepo,
    SqliteModelCatalogRepo, SqliteOnboardingRepo, SqliteOutputBytesRepo, SqlitePairedClientRepo,
    SqlitePermissionRepo, SqlitePlanRepo, SqlitePreviewRepo, SqliteProjectRepo,
    SqlitePromptQueueRepo, SqliteQuestionRepo, SqliteRemoteAuditRepo, SqliteReportRepo,
    SqliteReviewRepo, SqliteRuleRepo, SqliteSearchIndex, SqliteSecretRepo, SqliteSettingsRepo,
    SqliteStorageMarks, SqliteSummaryRepo, SqliteTaskRepo, SqliteTemplateRepo, SqliteToolingRepo,
    SqliteUpdateSettings, SqliteUploadRepo, SqliteUsageRepo,
};
pub use restore::apply_pending_restore;

use crate::db::Db;
use kas_app::AppResult;
use std::path::Path;

/// Open SQLite store with migrations applied.
///
/// Repository handles obtained via [`Store::projects`] and friends share one connection
/// guarded by a mutex; all SQL runs on `spawn_blocking` worker threads.
#[derive(Clone)]
pub struct Store {
    db: Db,
}

impl Store {
    /// Opens (or creates) the database at `path`, creating parent directories as needed,
    /// then runs migrations (with a before-migration backup when upgrading a file DB).
    ///
    /// # Errors
    /// Returns [`kas_app::AppError`] on I/O, SQLite, schema-too-new, or migration failure.
    pub fn open(path: &Path) -> AppResult<Self> {
        Self::try_open(path).map_err(Into::into)
    }

    /// Like [`Self::open`], but returns [`StoreError`] (for daemon `SchemaTooNew` handling).
    ///
    /// # Errors
    /// I/O, SQLite, schema-too-new, or migration failure.
    pub fn try_open(path: &Path) -> Result<Self, StoreError> {
        let db = Db::open_path(path)?;
        db.ensure_backups_dir()?;
        Ok(Self { db })
    }

    /// Opens an in-memory database with the same migrations (for tests).
    ///
    /// # Errors
    /// Returns [`kas_app::AppError::Storage`] on SQLite or migration failure.
    pub fn open_in_memory() -> AppResult<Self> {
        Ok(Self {
            db: Db::open_memory()?,
        })
    }

    /// Backup adapter sharing this store's connection (file-backed stores only).
    ///
    /// # Errors
    /// Returns [`kas_app::AppError::Storage`] when the store has no data directory.
    pub fn backups(&self) -> AppResult<SqliteBackupStore> {
        let data_dir = self
            .db
            .data_dir()
            .ok_or_else(|| StoreError::Internal("backups require a file-backed store".into()))?
            .to_path_buf();
        let db_path = self
            .db
            .db_path()
            .ok_or_else(|| StoreError::Internal("backups require a file-backed store".into()))?
            .to_path_buf();
        Ok(SqliteBackupStore::new(self.db.clone(), data_dir, db_path))
    }

    /// Archive writer sharing this store's connection.
    #[must_use]
    pub fn archive_writer(&self) -> ArchiveWriter {
        ArchiveWriter::new(self.db.clone())
    }

    /// Project repository handle sharing this store's connection.
    #[must_use]
    pub fn projects(&self) -> SqliteProjectRepo {
        SqliteProjectRepo::new(self.db.clone())
    }

    /// Storage Auto timers and approval requests.
    #[must_use]
    pub fn storage_marks(&self) -> SqliteStorageMarks {
        SqliteStorageMarks::new(self.db.clone())
    }

    /// One-step identity undo repository.
    #[must_use]
    pub fn identity_undo(&self) -> SqliteIdentityUndoRepo {
        SqliteIdentityUndoRepo::new(self.db.clone())
    }

    /// Provider limit timer repository.
    #[must_use]
    pub fn limit_timers(&self) -> SqliteLimitTimerRepo {
        SqliteLimitTimerRepo::new(self.db.clone())
    }

    /// Prompts queued behind running turns.
    #[must_use]
    pub fn prompt_queue(&self) -> SqlitePromptQueueRepo {
        SqlitePromptQueueRepo::new(self.db.clone())
    }

    /// Latest account-usage snapshot repository.
    #[must_use]
    pub fn account_usage(&self) -> SqliteAccountUsageRepo {
        SqliteAccountUsageRepo::new(self.db.clone())
    }

    /// Agent repository handle sharing this store's connection.
    #[must_use]
    pub fn agents(&self) -> SqliteAgentRepo {
        SqliteAgentRepo::new(self.db.clone())
    }

    /// Task repository handle sharing this store's connection.
    #[must_use]
    pub fn tasks(&self) -> SqliteTaskRepo {
        SqliteTaskRepo::new(self.db.clone())
    }

    /// Plan node, edge and phase repository handle sharing this store's connection.
    #[must_use]
    pub fn plans(&self) -> SqlitePlanRepo {
        SqlitePlanRepo::new(self.db.clone())
    }

    /// Rule-metadata repository handle sharing this store's connection.
    #[must_use]
    pub fn rules(&self) -> SqliteRuleRepo {
        SqliteRuleRepo::new(self.db.clone())
    }

    /// Delivered context-pack snapshot repository sharing this store's connection.
    #[must_use]
    pub fn context_snapshots(&self) -> SqliteContextSnapshotRepo {
        SqliteContextSnapshotRepo::new(self.db.clone())
    }

    /// Message repository handle sharing this store's connection.
    #[must_use]
    pub fn messages(&self) -> SqliteMessageRepo {
        SqliteMessageRepo::new(self.db.clone())
    }

    /// Chat attachment repository handle sharing this store's connection.
    #[must_use]
    pub fn attachments(&self) -> SqliteAttachmentRepo {
        SqliteAttachmentRepo::new(self.db.clone())
    }

    /// Unfinished chunked uploads sharing this store's connection.
    #[must_use]
    pub fn uploads(&self) -> SqliteUploadRepo {
        SqliteUploadRepo::new(self.db.clone())
    }

    /// Preview screenshots and settings sharing this store's connection.
    #[must_use]
    pub fn preview(&self) -> SqlitePreviewRepo {
        SqlitePreviewRepo::new(self.db.clone())
    }

    /// Self-update settings sharing this store's connection.
    #[must_use]
    pub fn update_settings(&self) -> SqliteUpdateSettings {
        SqliteUpdateSettings::new(self.db.clone())
    }

    /// Stored work-report repository sharing this store's connection.
    #[must_use]
    pub fn reports(&self) -> SqliteReportRepo {
        SqliteReportRepo::new(self.db.clone())
    }

    /// Project-feed repository sharing this store's connection.
    #[must_use]
    pub fn feed(&self) -> SqliteFeedRepo {
        SqliteFeedRepo::new(self.db.clone())
    }

    /// Autonomy policy and run-state repository sharing this store's connection.
    #[must_use]
    pub fn autonomy(&self) -> SqliteAutonomyRepo {
        SqliteAutonomyRepo::new(self.db.clone())
    }

    /// Secret metadata repository sharing this store's connection.
    #[must_use]
    pub fn secrets(&self) -> SqliteSecretRepo {
        SqliteSecretRepo::new(self.db.clone())
    }

    /// Settings changeset repository sharing this store's connection.
    #[must_use]
    pub fn changesets(&self) -> SqliteChangesetRepo {
        SqliteChangesetRepo::new(self.db.clone())
    }

    /// Onboarding findings repository sharing this store's connection.
    #[must_use]
    pub fn onboarding(&self) -> SqliteOnboardingRepo {
        SqliteOnboardingRepo::new(self.db.clone())
    }

    /// Coordinator question repository sharing this store's connection.
    #[must_use]
    pub fn questions(&self) -> SqliteQuestionRepo {
        SqliteQuestionRepo::new(self.db.clone())
    }

    /// MCP server and skill repository sharing this store's connection.
    #[must_use]
    pub fn tooling(&self) -> SqliteToolingRepo {
        SqliteToolingRepo::new(self.db.clone())
    }

    /// Token usage ledger and standing budgets.
    #[must_use]
    pub fn usage(&self) -> SqliteUsageRepo {
        SqliteUsageRepo::new(self.db.clone())
    }

    /// Costs of past command runs.
    #[must_use]
    pub fn command_history(&self) -> SqliteCommandHistoryRepo {
        SqliteCommandHistoryRepo::new(self.db.clone())
    }

    /// Command runs without a result.
    #[must_use]
    pub fn command_journal(&self) -> SqliteCommandJournalRepo {
        SqliteCommandJournalRepo::new(self.db.clone())
    }

    /// Command-output byte counters.
    #[must_use]
    pub fn output_bytes(&self) -> SqliteOutputBytesRepo {
        SqliteOutputBytesRepo::new(self.db.clone())
    }
    /// Forge-link repository sharing this store's connection.
    #[must_use]
    pub fn forge_links(&self) -> SqliteForgeLinkRepo {
        SqliteForgeLinkRepo::new(self.db.clone())
    }
    /// Merge-queue entry repository sharing this store's connection.
    #[must_use]
    pub fn merge_queue(&self) -> SqliteMergeQueueRepo {
        SqliteMergeQueueRepo::new(self.db.clone())
    }
    /// Paired remote-device repository sharing this store's connection.
    #[must_use]
    pub fn paired_clients(&self) -> SqlitePairedClientRepo {
        SqlitePairedClientRepo::new(self.db.clone())
    }
    /// Remote-device audit repository sharing this store's connection.
    #[must_use]
    pub fn remote_audit(&self) -> SqliteRemoteAuditRepo {
        SqliteRemoteAuditRepo::new(self.db.clone())
    }
    /// Task-review repository sharing this store's connection.
    #[must_use]
    pub fn reviews(&self) -> SqliteReviewRepo {
        SqliteReviewRepo::new(self.db.clone())
    }
    /// Permission request repository handle sharing this store's connection.
    #[must_use]
    pub fn permissions(&self) -> SqlitePermissionRepo {
        SqlitePermissionRepo::new(self.db.clone())
    }

    /// Model settings repository handle sharing this store's connection.
    #[must_use]
    pub fn settings(&self) -> SqliteSettingsRepo {
        SqliteSettingsRepo::new(self.db.clone())
    }

    /// Imported project templates sharing this store's connection.
    #[must_use]
    pub fn templates(&self) -> SqliteTemplateRepo {
        SqliteTemplateRepo::new(self.db.clone())
    }

    /// Discovered model catalog repository handle sharing this store's connection.
    #[must_use]
    pub fn model_catalogs(&self) -> SqliteModelCatalogRepo {
        SqliteModelCatalogRepo::new(self.db.clone())
    }

    /// Event log handle sharing this store's connection.
    #[must_use]
    pub fn event_log(&self) -> SqliteEventLog {
        SqliteEventLog::new(self.db.clone())
    }

    /// Memory-record repository handle sharing this store's connection.
    #[must_use]
    pub fn memory(&self) -> SqliteMemoryRepo {
        SqliteMemoryRepo::new(self.db.clone())
    }

    /// Code-map repository handle sharing this store's connection.
    #[must_use]
    pub fn code_map(&self) -> SqliteCodeMapRepo {
        SqliteCodeMapRepo::new(self.db.clone())
    }

    /// Module-summary repository handle sharing this store's connection.
    #[must_use]
    pub fn summaries(&self) -> SqliteSummaryRepo {
        SqliteSummaryRepo::new(self.db.clone())
    }

    /// Keyword and vector search index sharing this store's connection.
    #[must_use]
    pub fn search_index(&self) -> SqliteSearchIndex {
        SqliteSearchIndex::new(self.db.clone())
    }
}

/// Creates a file-backed [`Store`] at `path` (see [`Store::open`]).
///
/// # Errors
/// Returns [`kas_app::AppError`] on I/O, SQLite or migration failure.
pub fn open(path: &Path) -> AppResult<Store> {
    Store::open(path)
}

/// Creates an in-memory [`Store`] (see [`Store::open_in_memory`]).
///
/// # Errors
/// Returns [`kas_app::AppError::Storage`] on SQLite or migration failure.
pub fn open_in_memory() -> AppResult<Store> {
    Store::open_in_memory()
}
