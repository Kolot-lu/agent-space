//! Wiring of the project-archive adapters, shared by `serve` and the offline CLI.

use crate::secrets_backend::SecretsBackend;
use kas_app::ports::{FolderScanner, IdGen, RepoCloner};
use kas_app::{
    AgentRepo, ArchiveDeps, ArchiveOrigin, DataService, EventBus, ProjectRepo, SecretRedaction,
    SecretRepo, SettingsRepo,
};
use kas_runtime::{FsArchiveUnpacker, GitFolderScanner, GitRepoCloner};
use kas_store::{ArchiveReader, SCHEMA_VERSION, Store};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

/// Adapters for export, inspect and import over `store`. `redaction` masks seeded secret
/// values; `bus` announces imported projects when a daemon is running.
pub(crate) fn archive_deps(
    store: &Store,
    redaction: Option<Arc<SecretRedaction>>,
    bus: Option<Arc<dyn EventBus>>,
) -> ArchiveDeps {
    let ids: Arc<dyn IdGen> = Arc::new(crate::system::UuidV7IdGen);
    ArchiveDeps {
        importer: Arc::new(store.archive_importer(ids)),
        cloner: Arc::new(GitRepoCloner::new()) as Arc<dyn RepoCloner>,
        scanner: Arc::new(GitFolderScanner::new()) as Arc<dyn FolderScanner>,
        bus,
        sink: Arc::new(store.archive_writer()),
        source: Arc::new(ArchiveReader::new()),
        unpacker: Arc::new(FsArchiveUnpacker::in_system_temp()),
        secrets: Arc::new(store.secrets()) as Arc<dyn SecretRepo>,
        redaction,
        origin: ArchiveOrigin {
            device_name: device_name(),
            os: match std::env::consts::OS {
                "macos" | "linux" | "windows" => std::env::consts::OS.to_owned(),
                other => other.to_owned(),
            },
        },
    }
}

/// A [`DataService`] over the database in `data_dir`, without starting a daemon.
///
/// # Errors
/// The data dir has no database, or it cannot be opened.
pub(crate) fn offline_data_service(data_dir: &Path) -> anyhow::Result<Arc<DataService>> {
    let db_path = data_dir.join("kas.db");
    if !db_path.is_file() {
        anyhow::bail!("no database in {}", data_dir.display());
    }
    let store = Store::try_open(&db_path).map_err(|err| anyhow::anyhow!("{err}"))?;
    let vault = SecretsBackend::from_env()?.open(data_dir)?;
    let agents = Arc::new(store.agents()) as Arc<dyn AgentRepo>;
    let redaction = SecretRedaction::new(Arc::new(store.secrets()), vault, Arc::clone(&agents));
    let data = DataService::new(
        Arc::new(
            store
                .backups()
                .map_err(|err| anyhow::anyhow!("backup adapter: {err}"))?,
        ),
        Arc::new(store.settings()) as Arc<dyn SettingsRepo>,
        Arc::new(store.projects()) as Arc<dyn ProjectRepo>,
        agents,
        SCHEMA_VERSION,
    );
    data.attach_archive(archive_deps(&store, Some(redaction), None));
    Ok(data)
}

/// Name of this device, as the archive manifest and Preview screenshots report it.
pub(crate) fn device_name() -> String {
    ["HOSTNAME", "COMPUTERNAME"]
        .iter()
        .find_map(|key| std::env::var(key).ok().filter(|value| !value.is_empty()))
        .or_else(|| {
            Command::new("hostname")
                .output()
                .ok()
                .and_then(|out| String::from_utf8(out.stdout).ok())
                .map(|text| text.trim().to_owned())
                .filter(|text| !text.is_empty())
        })
        .unwrap_or_else(|| "unknown device".to_owned())
}
