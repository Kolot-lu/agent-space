//! Pending restore, data backups service, and schema-too-new handling for compose.

use kas_app::{AgentRepo, BackupStore, DataService, ProjectRepo, SecretRedaction, SettingsRepo};
use kas_store::{SCHEMA_VERSION, Store, apply_pending_restore};
use std::path::Path;
use std::sync::Arc;

/// Distinct error so the binary can print the schema-too-new message without a stack trace.
#[derive(Debug)]
pub struct SchemaTooNewError {
    /// `user_version` found on disk.
    pub found: u32,
    /// Schema this build supports.
    pub supported: u32,
}

impl std::fmt::Display for SchemaTooNewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "This database was created by a newer Kolot Agent Space (schema {}, this app supports {}). Update the app, or restore an older backup: kas backup list / kas backup restore <name>.",
            self.found, self.supported
        )
    }
}

impl std::error::Error for SchemaTooNewError {}

/// Applies `<data>/restore-pending.db` when present (caller must already hold the TCP bind).
pub(super) fn apply_staged_restore(data_dir: &Path) -> anyhow::Result<()> {
    match apply_pending_restore(data_dir) {
        Ok(true) => {
            tracing::info!("applied staged restore-pending.db");
            Ok(())
        }
        Ok(false) => Ok(()),
        Err(err) => Err(anyhow::anyhow!("apply pending restore: {err}")),
    }
}

/// Opens the store, mapping [`kas_store::StoreError::SchemaTooNew`] to [`SchemaTooNewError`].
pub(super) fn open_store(db_path: &Path) -> anyhow::Result<Store> {
    match Store::try_open(db_path) {
        Ok(store) => Ok(store),
        Err(kas_store::StoreError::SchemaTooNew { found, supported }) => {
            Err(SchemaTooNewError { found, supported }.into())
        }
        Err(err) => Err(anyhow::anyhow!("{err}")),
    }
}

/// Builds [`DataService`] and starts the best-effort daily backup loop.
pub(super) fn wire_data_service(
    store: &Store,
    settings_repo: Arc<dyn SettingsRepo>,
    projects: Arc<dyn ProjectRepo>,
    agents: Arc<dyn AgentRepo>,
    redaction: Option<Arc<SecretRedaction>>,
    bus: Arc<dyn kas_app::EventBus>,
) -> anyhow::Result<Arc<DataService>> {
    let backup_store: Arc<dyn BackupStore> = Arc::new(
        store
            .backups()
            .map_err(|err| anyhow::anyhow!("backup adapter: {err}"))?,
    );
    let data = DataService::new(
        backup_store,
        settings_repo,
        projects,
        agents,
        SCHEMA_VERSION,
    );
    data.attach_archive(crate::archive_deps::archive_deps(
        store,
        redaction,
        Some(bus),
    ));
    let daily = Arc::clone(&data);
    tokio::spawn(async move {
        spawn_daily_backup_loop(daily).await;
    });
    Ok(data)
}

async fn spawn_daily_backup_loop(data: Arc<DataService>) {
    if let Err(err) = data.run_daily().await {
        tracing::warn!(%err, "daily backup on start failed");
    }
    let mut ticker = tokio::time::interval(std::time::Duration::from_hours(1));
    ticker.tick().await; // skip immediate tick (already ran above)
    loop {
        ticker.tick().await;
        if let Err(err) = data.run_daily().await {
            tracing::warn!(%err, "hourly daily backup failed");
        }
    }
}
