//! Builds the [`UpdateService`] over the real adapters.

use super::feed::HttpReleaseFeed;
use super::installer::{ExeInstaller, RestartRequest};
use super::options::UpdateOptions;
use super::state_file::JsonStateFile;
use kas_app::{
    AgentService, AppError, AppResult, Clock, DataService, DownloadProgress, ReleaseCandidate,
    ReleaseFeed, StagedUpdate, UpdatePorts, UpdateService,
};
use kas_runtime::update::Version;
use kas_server::ShutdownHandle;
use std::cmp::Ordering;
use std::path::Path;
use std::sync::Arc;

/// The update service and the flag its installer raises to ask for a restart.
#[derive(Clone)]
pub struct UpdateRuntime {
    /// The life-cycle service shared by `/ui` and the background loop.
    pub service: Arc<UpdateService>,
    /// Raised once the swap is done and the daemon should restart after stopping.
    pub restart: Arc<RestartRequest>,
    /// The options the service was built from.
    pub options: UpdateOptions,
    /// Stops the daemon gracefully; the installer raises it after the swap.
    pub shutdown: ShutdownHandle,
}

/// Feed used when no release source is configured: always up to date.
struct NoFeed;

#[async_trait::async_trait]
impl ReleaseFeed for NoFeed {
    async fn latest_after(&self, _current: &str) -> AppResult<Option<ReleaseCandidate>> {
        Ok(None)
    }

    async fn download(
        &self,
        _candidate: &ReleaseCandidate,
        _progress: DownloadProgress,
    ) -> AppResult<StagedUpdate> {
        Err(AppError::Runtime("no release feed is configured".into()))
    }
}

/// Orders plain `MAJOR.MINOR.PATCH` versions; anything else compares as text.
fn compare(left: &str, right: &str) -> Ordering {
    match (Version::parse(left), Version::parse(right)) {
        (Ok(left), Ok(right)) => left.cmp(&right),
        _ => left.cmp(right),
    }
}

/// Everything [`build`] takes from the composed daemon.
pub(crate) struct Inputs<'a> {
    pub(crate) options: &'a UpdateOptions,
    pub(crate) data_dir: &'a Path,
    pub(crate) store: &'a kas_store::Store,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) agents: Arc<AgentService>,
    pub(crate) data: Arc<DataService>,
}

/// Builds the service with the real feed, installer, state file and settings store, and loads
/// the stored settings.
pub(crate) async fn build(inputs: Inputs<'_>) -> anyhow::Result<UpdateRuntime> {
    let Inputs {
        options,
        data_dir,
        store,
        clock,
        agents,
        data,
    } = inputs;
    let shutdown = ShutdownHandle::new();
    let exe = options.exe_path();
    let restart = Arc::new(RestartRequest::default());
    let feed: Arc<dyn ReleaseFeed> = match &options.feed_base {
        Some(base) => Arc::new(
            HttpReleaseFeed::new(
                base,
                options.keys.clone(),
                &options.triple,
                exe.clone(),
                data_dir.to_path_buf(),
            )
            .map_err(|err| anyhow::anyhow!("{err}"))?,
        ),
        None => Arc::new(NoFeed),
    };
    let installer = ExeInstaller::new(
        options,
        exe,
        data_dir.to_path_buf(),
        shutdown.clone(),
        Arc::clone(&restart),
    );
    let ports = UpdatePorts {
        feed,
        installer: Arc::new(installer),
        state: Arc::new(JsonStateFile::new(data_dir)),
        settings: Arc::new(store.update_settings()),
        clock,
    };
    let service = UpdateService::new(ports, agents, data, options.version.clone(), compare);
    service
        .start()
        .await
        .map_err(|err| anyhow::anyhow!("load update settings: {err}"))?;
    Ok(UpdateRuntime {
        service,
        restart,
        options: options.clone(),
        shutdown,
    })
}
