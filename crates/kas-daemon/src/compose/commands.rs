//! Wire [`CommandService`] for the daemon (runner, monitor, parsers, ticker, governor).

use kas_app::ports::{CommandRunner, HostProbe, ProgressParsers, SettingsRepo, SystemMonitor};
use kas_app::{
    CommandDeps, CommandLimits, CommandService, Deps, EventBus, MessageDeliverer, ResourceGovernor,
};
use kas_runtime::{ProcessCommandRunner, RunnerProgressParsers, SysinfoHostProbe, SysinfoMonitor};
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
) -> anyhow::Result<Arc<CommandService>> {
    let sys = SysinfoMonitor::new().map_err(|err| anyhow::anyhow!("system monitor: {err}"))?;
    let parsers: Arc<dyn ProgressParsers> = Arc::new(RunnerProgressParsers::new());
    let runner: Arc<dyn CommandRunner> = Arc::new(ProcessCommandRunner::new());
    let monitor: Arc<dyn SystemMonitor> = Arc::new(sys);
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
        },
        Arc::clone(&governor),
    );
    service.spawn_ticker(Duration::from_secs(2));
    Ok(service)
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
