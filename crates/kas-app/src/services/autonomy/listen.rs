//! Budget checks on token-usage events.

use super::service::AutonomyService;
use crate::AppEvent;
use kas_domain::AgentEventKind;
use std::sync::{Arc, Weak};

pub(super) fn spawn(service: &Arc<AutonomyService>) {
    let Ok(handle) = tokio::runtime::Handle::try_current() else {
        return;
    };
    let weak = Arc::downgrade(service);
    handle.spawn(async move {
        listen(weak).await;
    });
}

async fn listen(weak: Weak<AutonomyService>) {
    let mut stream = {
        let Some(service) = weak.upgrade() else {
            return;
        };
        service.deps.bus.subscribe()
    };
    while let Some(event) = stream.next().await {
        let Some(service) = weak.upgrade() else {
            return;
        };
        let AppEvent::AgentEventAppended { event } = event else {
            continue;
        };
        if !matches!(event.kind, AgentEventKind::Usage { .. }) {
            continue;
        }
        let Ok(Some(agent)) = service.deps.agents.get(event.agent_id).await else {
            continue;
        };
        if let Err(err) = service.check_budget(agent.project_id(), false).await {
            tracing::warn!(%err, "autonomy check_budget after usage failed");
        }
    }
}
