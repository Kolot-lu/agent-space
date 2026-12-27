//! Wire [`CommandService`] for the daemon (runner, monitor, parsers, ticker, governor).

use kas_app::ports::{
    CommandHistoryRepo, CommandJournalRepo, CommandRunner, HostProbe, OutputBytesRepo,
    ProgressParsers, RunLogStore, SettingsRepo, SystemMonitor,
};
use kas_app::{
    CommandDeps, CommandLimits, CommandService, Deps, EventBus, MessageDeliverer, ResourceGovernor,
};
use kas_runtime::{
    FileRunLogStore, ProcessCommandRunner, RunnerProgressParsers, SysinfoHostProbe, SysinfoMonitor,
};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// Builds a host probe and loads the process-wide resource governor.
///
/// # Errors
/// Returns when the host probe cannot be initialised or settings load fails.
pub(super) async fn build_resource_governor(
    bus: Arc<dyn EventBus>,
    settings: Arc<dyn SettingsRepo>,
) -> anyhow::Result<Arc<ResourceGovernor>> {
    let probe = SysinfoHostProbe::new().map_err(|err| anyhow::anyhow!("host probe: {err}"))?;
    load_resource_governor(bus, settings, Arc::new(probe) as Arc<dyn HostProbe>).await
}

/// Builds the process-wide command queue, resource governor and 2 s admission ticker.
///
/// Notify goes through the shared [`MessageDeliverer`] so Paused agents hold kill/result notices.
/// Stored resources and command limits are loaded before the governor is built.
///
/// # Errors
/// Returns when the system monitor or host probe cannot be initialised or settings load fails.
pub(super) async fn build_command_service(
    deps: &Deps,
    deliverer: Arc<dyn MessageDeliverer>,
    settings: Arc<dyn SettingsRepo>,
    storage: Arc<kas_app::StorageService>,
    governor: Arc<ResourceGovernor>,
    data_dir: &Path,
    store: &kas_store::Store,
) -> anyhow::Result<Arc<CommandService>> {
    let sys = SysinfoMonitor::new().map_err(|err| anyhow::anyhow!("system monitor: {err}"))?;
    let parsers: Arc<dyn ProgressParsers> = Arc::new(RunnerProgressParsers::new());
    let runner: Arc<dyn CommandRunner> = Arc::new(ProcessCommandRunner::new());
    let monitor: Arc<dyn SystemMonitor> = Arc::new(sys);
    let output_bytes: Arc<dyn OutputBytesRepo> = Arc::new(store.output_bytes());
    let journal: Arc<dyn CommandJournalRepo> = Arc::new(store.command_journal());
    let history: Arc<dyn CommandHistoryRepo> = Arc::new(store.command_history());
    let run_logs: Arc<dyn RunLogStore> = Arc::new(FileRunLogStore::new(data_dir));
    storage.bind_run_logs(Arc::clone(&run_logs));
    let service = CommandService::new(
        CommandDeps {
            parsers,
            runner,
            deliverer,
            monitor,
            bus: Arc::clone(&deps.bus),
            clock: Arc::clone(&deps.clock),
            ids: Arc::clone(&deps.ids),
            projects: Arc::clone(&deps.projects),
            agents: Arc::clone(&deps.agents),
            settings,
            storage: Some(storage),
            run_logs: Some(Arc::clone(&run_logs)),
            output_bytes: Some(output_bytes),
            journal: Some(journal),
            history: Some(history),
        },
        Arc::clone(&governor),
    );
    service.spawn_ticker(Duration::from_secs(2));
    spawn_run_log_prune(run_logs, Arc::clone(&deps.clock));
    Ok(service)
}

fn spawn_run_log_prune(store: Arc<dyn RunLogStore>, clock: Arc<dyn kas_app::Clock>) {
    tokio::spawn(async move {
        if let Err(err) = store.prune(clock.now()) {
            tracing::warn!(%err, "command run log prune on daemon start failed");
        }
    });
}

/// Loads stored resources and builds a governor the same way compose does.
///
/// # Errors
/// Settings load failures.
pub(crate) async fn load_resource_governor(
    bus: Arc<dyn EventBus>,
    settings: Arc<dyn SettingsRepo>,
    probe: Arc<dyn HostProbe>,
) -> anyhow::Result<Arc<ResourceGovernor>> {
    let stored = settings
        .load_resources()
        .await
        .map_err(|err| anyhow::anyhow!("load resources: {err}"))?;
    let manual_limits = settings
        .load_command_limits()
        .await
        .map_err(|err| anyhow::anyhow!("load command limits: {err}"))?
        .unwrap_or_else(CommandLimits::default);
    Ok(Arc::new(ResourceGovernor::new(
        bus,
        settings,
        probe,
        stored,
        manual_limits,
    )))
}
