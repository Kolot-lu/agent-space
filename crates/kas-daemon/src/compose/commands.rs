//! Wire [`CommandService`] for the daemon (runner, monitor, parsers, ticker).

use kas_app::ports::{CommandRunner, ProgressParsers, SystemMonitor};
use kas_app::{
    CommandDeps, CommandLimits, CommandService, Deps, MailboxNotifier, MailboxService,
    MessageDeliverer,
};
use kas_runtime::{ProcessCommandRunner, RunnerProgressParsers, SysinfoMonitor};
use std::sync::Arc;
use std::time::Duration;

/// Builds the process-wide command queue and starts its 2 s admission ticker.
///
/// Notify goes through [`MailboxNotifier`] so Paused agents hold kill/result notices.
///
/// # Errors
/// Returns when the system monitor cannot be initialised.
pub(super) fn build_command_service(
    deps: &Deps,
    mailbox: &Arc<MailboxService>,
) -> anyhow::Result<Arc<CommandService>> {
    let sys = SysinfoMonitor::new().map_err(|err| anyhow::anyhow!("system monitor: {err}"))?;
    let parsers: Arc<dyn ProgressParsers> = Arc::new(RunnerProgressParsers::new());
    let runner: Arc<dyn CommandRunner> = Arc::new(ProcessCommandRunner::new());
    let monitor: Arc<dyn SystemMonitor> = Arc::new(sys);
    let deliverer: Arc<dyn MessageDeliverer> =
        MailboxNotifier::new(Arc::clone(mailbox), Arc::clone(&deps.agents));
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
        },
        CommandLimits::default(),
    );
    service.spawn_ticker(Duration::from_secs(2));
    Ok(service)
}
