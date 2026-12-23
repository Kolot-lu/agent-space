//! Agent session policy: idle sleep, low-memory sleep and the live-session cap.

use super::runtime::RuntimeInput;
use kas_app::ports::SystemMonitor;
use kas_app::{AgentService, MailboxService, SessionPorts, SessionService};
use kas_runtime::SysinfoMonitor;
use std::sync::Arc;
use std::time::Duration;

/// How often idle timeouts, approved tasks and memory are checked.
const TICK: Duration = Duration::from_secs(30);

/// Loads the stored policy and applies its cap to `agents`.
///
/// # Errors
/// System monitor initialisation or policy load failures.
pub(super) async fn build(
    input: &RuntimeInput<'_>,
    agents: &Arc<AgentService>,
    mailbox: &Arc<MailboxService>,
) -> anyhow::Result<Arc<SessionService>> {
    let monitor = SysinfoMonitor::new().map_err(|err| anyhow::anyhow!("system monitor: {err}"))?;
    SessionService::new(SessionPorts {
        deps: input.deps.clone(),
        agents: Arc::clone(agents),
        mailbox: Arc::clone(mailbox),
        settings: Arc::clone(&input.settings_repo),
        monitor: Arc::new(monitor) as Arc<dyn SystemMonitor>,
        governor: Arc::clone(&input.governor),
    })
    .await
    .map_err(|err| anyhow::anyhow!("load session policy: {err}"))
}

/// Starts the ticker and the agents queued before the restart. Call once every service the
/// agents use is bound.
pub(super) fn start(sessions: &Arc<SessionService>, agents: &Arc<AgentService>) {
    sessions.spawn_background(TICK);
    let agents = Arc::clone(agents);
    tokio::spawn(async move { agents.pump_queue().await });
}
