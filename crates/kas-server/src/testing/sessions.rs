//! In-memory [`SessionService`] for UI harnesses.

use kas_app::testing::{FakeSettingsRepo, FakeSystemMonitor};
use kas_app::{AgentService, Deps, MailboxService, ResourceGovernor, SessionPorts, SessionService};
use std::sync::Arc;

/// Builds a session service over a fresh settings fake and a calm system monitor.
pub async fn test_sessions(
    deps: &Deps,
    agents: &Arc<AgentService>,
    mailbox: &Arc<MailboxService>,
    governor: &Arc<ResourceGovernor>,
) -> Arc<SessionService> {
    SessionService::new(SessionPorts {
        deps: deps.clone(),
        agents: Arc::clone(agents),
        mailbox: Arc::clone(mailbox),
        settings: Arc::new(FakeSettingsRepo::new()),
        monitor: Arc::new(FakeSystemMonitor::new()),
        governor: Arc::clone(governor),
    })
    .await
    .expect("in-memory session policy load")
}
