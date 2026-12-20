//! Cancel a worker's open questions when that agent stops or fails.

use super::QuestionService;
use crate::AppEvent;
use kas_domain::{Agent, AgentStatus};
use std::sync::{Arc, Weak};

pub(super) fn spawn(service: &Arc<QuestionService>) {
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        runtime.spawn(watch_asker_status(Arc::downgrade(service)));
    }
}

async fn watch_asker_status(weak: Weak<QuestionService>) {
    let Some(bus) = weak.upgrade().map(|service| Arc::clone(&service.deps.bus)) else {
        return;
    };
    let mut events = bus.subscribe();
    while let Some(event) = events.next().await {
        let Some(service) = weak.upgrade() else {
            break;
        };
        cancel_if_asker_stopped(&service, event).await;
    }
}

async fn cancel_if_asker_stopped(service: &QuestionService, event: AppEvent) {
    let AppEvent::AgentSaved { agent } = event else {
        return;
    };
    if !asker_is_gone(&agent) {
        return;
    }
    if let Err(err) = service.cancel_open_for_asker(agent.id()).await {
        tracing::warn!(%err, "cancel questions after asker stop failed");
    }
}

fn asker_is_gone(agent: &Agent) -> bool {
    matches!(
        agent.status(),
        AgentStatus::Stopped | AgentStatus::Failed { .. }
    )
}
