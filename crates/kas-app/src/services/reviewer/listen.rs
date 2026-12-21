//! Pump the next review when the project's reviewer agent becomes Idle.

use super::REVIEWER_ROLE;
use super::service::ReviewerService;
use crate::AppEvent;
use kas_domain::AgentStatus;
use std::sync::{Arc, Weak};

pub(super) fn spawn(service: &Arc<ReviewerService>) {
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return;
    };
    runtime.spawn(watch_reviewer_idle(Arc::downgrade(service)));
}

async fn watch_reviewer_idle(weak: Weak<ReviewerService>) {
    let Some(owner) = weak.upgrade() else {
        return;
    };
    let mut events = owner.deps.bus.subscribe();
    drop(owner);
    loop {
        let Some(event) = events.next().await else {
            break;
        };
        let Some(service) = weak.upgrade() else {
            break;
        };
        pump_if_reviewer_idle(&service, event).await;
    }
}

async fn pump_if_reviewer_idle(service: &ReviewerService, event: AppEvent) {
    let AppEvent::AgentSaved { agent } = event else {
        return;
    };
    let ready =
        agent.role().as_str() == REVIEWER_ROLE && matches!(agent.status(), AgentStatus::Idle);
    if !ready {
        return;
    }
    if let Err(err) = service.pump(agent.project_id()).await {
        tracing::warn!(%err, "reviewer pump after idle failed");
    }
}
