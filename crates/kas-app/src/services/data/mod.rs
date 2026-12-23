//! Device-wide backups, restore staging and project archives (`DataService`).

mod choices;
mod export;
mod import;
mod import_repos;
mod inspect;
mod types;
mod upgrade;

pub use choices::{
    ImportChoice, ImportMode, ImportProgress, ImportProgressFn, ImportReport, ImportRequest,
    ProjectImportReport, ProjectOutcome, RepoChoice, RepoOutcome, RepoReport, RepoSelection,
};
pub use types::{
    ArchiveDeps, ArchivePreview, ExportReport, ExportRequest, ExportSelection, FormatUpgrade,
    ProjectExport, ProjectPreview, RepoPreview,
};
pub use upgrade::{ENTITY_VERSION, UpgradeStep, run_chain, steps_for, upgrade_row};

use crate::ports::{
    AgentRepo, BackupInfo, BackupList, BackupReason, BackupStore, ProjectRepo, RestoreOutcome,
    SettingsRepo,
};
use crate::services::is_busy_status;
use crate::unix_secs::unix_now;
use crate::{AppError, AppResult};
use kas_domain::Agent;
use std::sync::{Arc, OnceLock};

/// Default number of daily backups to retain.
pub const DEFAULT_KEEP_DAILY: u32 = 7;
/// Inclusive `keep_daily` lower bound.
pub const KEEP_DAILY_MIN: u32 = 1;
/// Inclusive `keep_daily` upper bound.
pub const KEEP_DAILY_MAX: u32 = 60;

const KEEP_MANUAL: usize = 20;
const KEEP_BEFORE: usize = 5;
const DAY_SECS: i64 = 24 * 60 * 60;

/// Backups, retention and restore refusals.
pub struct DataService {
    backups: Arc<dyn BackupStore>,
    settings: Arc<dyn SettingsRepo>,
    projects: Arc<dyn ProjectRepo>,
    agents: Arc<dyn AgentRepo>,
    schema_version: u32,
    archive: OnceLock<ArchiveDeps>,
}

impl DataService {
    /// Builds a service over the backup adapter and settings/agent ports.
    #[must_use]
    pub fn new(
        backups: Arc<dyn BackupStore>,
        settings: Arc<dyn SettingsRepo>,
        projects: Arc<dyn ProjectRepo>,
        agents: Arc<dyn AgentRepo>,
        schema_version: u32,
    ) -> Arc<Self> {
        Arc::new(Self {
            backups,
            settings,
            projects,
            agents,
            schema_version,
            archive: OnceLock::new(),
        })
    }

    /// Installs the adapters for export and archive inspection. The first call wins.
    pub fn attach_archive(&self, deps: ArchiveDeps) {
        let _ = self.archive.set(deps);
    }

    /// Lists backups with data-dir metadata and current `keep_daily`.
    ///
    /// # Errors
    /// Propagates store failures.
    pub async fn list(&self) -> AppResult<BackupList> {
        let mut items = self.backups.list().await?;
        for item in &mut items {
            item.compatible = item.schema_version <= self.schema_version;
        }
        let db_size_bytes = std::fs::metadata(self.backups.db_path()).map_or(0, |meta| meta.len());
        Ok(BackupList {
            items,
            data_dir: self.backups.data_dir().display().to_string(),
            db_size_bytes,
            keep_daily: self.load_keep_daily().await?,
        })
    }

    /// Creates a manual backup and applies retention.
    ///
    /// # Errors
    /// Propagates store failures.
    pub async fn create(&self) -> AppResult<BackupInfo> {
        let info = self.backups.create(BackupReason::Manual).await?;
        self.apply_retention(&info.name).await?;
        Ok(info)
    }

    /// Creates the `before-update` backup taken right before a self-update swap, and applies
    /// retention.
    ///
    /// # Errors
    /// Propagates store failures; the update must not continue without this backup.
    pub async fn create_before_update(&self) -> AppResult<BackupInfo> {
        let info = self.backups.create(BackupReason::BeforeUpdate).await?;
        self.apply_retention(&info.name).await?;
        Ok(info)
    }

    /// Stages a restore when the backup is known, compatible, and no agent is busy.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for unknown names; [`AppError::Validation`] for
    /// incompatible backups or busy agents.
    pub async fn restore(&self, name: String) -> AppResult<RestoreOutcome> {
        let items = self.backups.list().await?;
        let Some(info) = items.into_iter().find(|item| item.name == name) else {
            return Err(AppError::NotFound {
                entity: "backup",
                id: name,
            });
        };
        if info.schema_version > self.schema_version {
            return Err(AppError::Validation("made by a newer app".to_owned()));
        }
        if self.any_restore_blocking_agent().await? {
            return Err(AppError::Validation(
                "pause or stop all agents before restoring".to_owned(),
            ));
        }
        self.backups.stage_restore(&name).await?;
        Ok(RestoreOutcome {
            restart_required: true,
        })
    }

    /// Creates a daily backup when the newest daily is at least 24 h old.
    ///
    /// # Errors
    /// Propagates store failures.
    pub async fn run_daily(&self) -> AppResult<Option<BackupInfo>> {
        let items = self.backups.list().await?;
        let now = unix_now();
        if let Some(newest) = items
            .iter()
            .filter(|item| item.reason == BackupReason::Daily)
            .max_by_key(|item| item.created_at)
            && now.saturating_sub(newest.created_at) < DAY_SECS
        {
            return Ok(None);
        }
        let info = self.backups.create(BackupReason::Daily).await?;
        self.apply_retention(&info.name).await?;
        Ok(Some(info))
    }

    /// Persists `keep_daily` (`1..=60`) and returns the stored value.
    ///
    /// # Errors
    /// [`AppError::Validation`] outside bounds; store failures otherwise.
    pub async fn set_keep_daily(&self, keep: u32) -> AppResult<u32> {
        if !(KEEP_DAILY_MIN..=KEEP_DAILY_MAX).contains(&keep) {
            return Err(AppError::Validation(format!(
                "keep_daily must be {KEEP_DAILY_MIN}..={KEEP_DAILY_MAX}"
            )));
        }
        self.settings.save_backup_keep_daily(keep).await?;
        Ok(keep)
    }

    async fn load_keep_daily(&self) -> AppResult<u32> {
        Ok(self
            .settings
            .load_backup_keep_daily()
            .await?
            .unwrap_or(DEFAULT_KEEP_DAILY))
    }

    async fn apply_retention(&self, keep_name: &str) -> AppResult<()> {
        let keep_daily = self.load_keep_daily().await? as usize;
        let items = self.backups.list().await?;
        self.prune_reason(&items, BackupReason::Daily, keep_daily, keep_name)
            .await?;
        self.prune_reason(&items, BackupReason::Manual, KEEP_MANUAL, keep_name)
            .await?;
        self.prune_reason(
            &items,
            BackupReason::BeforeMigration,
            KEEP_BEFORE,
            keep_name,
        )
        .await?;
        self.prune_reason(&items, BackupReason::BeforeRestore, KEEP_BEFORE, keep_name)
            .await?;
        self.prune_reason(&items, BackupReason::BeforeUpdate, KEEP_BEFORE, keep_name)
            .await?;
        Ok(())
    }

    async fn prune_reason(
        &self,
        items: &[BackupInfo],
        reason: BackupReason,
        keep: usize,
        protected: &str,
    ) -> AppResult<()> {
        let mut matching: Vec<&BackupInfo> = items.iter().filter(|i| i.reason == reason).collect();
        matching.sort_by_key(|i| std::cmp::Reverse(i.created_at));
        for item in matching.into_iter().skip(keep) {
            if item.name == protected {
                continue;
            }
            self.backups.delete(&item.name).await?;
        }
        Ok(())
    }

    async fn any_restore_blocking_agent(&self) -> AppResult<bool> {
        for project in self.projects.list().await? {
            let agents = self.agents.list_by_project(project.id()).await?;
            if agents.iter().map(Agent::status).any(is_busy_status) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
