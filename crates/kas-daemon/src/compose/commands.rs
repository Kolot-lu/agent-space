//! Wire [`CommandService`] for the daemon (runner, monitor, parsers, ticker).

use kas_app::ports::{CommandRunner, ProgressParsers, SettingsRepo, SystemMonitor};
use kas_app::{
    CommandDeps, CommandService, Deps, MailboxNotifier, MailboxService, MessageDeliverer,
};
use kas_runtime::{ProcessCommandRunner, RunnerProgressParsers, SysinfoMonitor};
use std::sync::Arc;
use std::time::Duration;

/// Builds the process-wide command queue and starts its 2 s admission ticker.
///
/// Notify goes through [`MailboxNotifier`] so Paused agents hold kill/result notices.
/// Limits are loaded from settings (defaults when unset).
///
/// # Errors
/// Returns when the system monitor cannot be initialised or settings load fails.
pub(super) async fn build_command_service(
    deps: &Deps,
    mailbox: &Arc<MailboxService>,
    settings: Arc<dyn SettingsRepo>,
) -> anyhow::Result<Arc<CommandService>> {
    let sys = SysinfoMonitor::new().map_err(|err| anyhow::anyhow!("system monitor: {err}"))?;
    let parsers: Arc<dyn ProgressParsers> = Arc::new(RunnerProgressParsers::new());
    let runner: Arc<dyn CommandRunner> = Arc::new(ProcessCommandRunner::new());
    let monitor: Arc<dyn SystemMonitor> = Arc::new(sys);
    let deliverer: Arc<dyn MessageDeliverer> =
        MailboxNotifier::new(Arc::clone(mailbox), Arc::clone(&deps.agents));
    let limits = settings
        .load_command_limits()
        .await
        .map_err(|err| anyhow::anyhow!("load command limits: {err}"))?
        .unwrap_or_default();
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
        },
        limits,
    );
    service.spawn_ticker(Duration::from_secs(2));
    Ok(service)
}
