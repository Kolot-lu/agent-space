//! Lets agents stop waiting when they or their task are gone, and sends what a restart
//! left unsent.

use super::QuestionService;
use crate::{AppEvent, AppResult};
use kas_domain::{AgentStatus, TaskStatus};
use std::sync::{Arc, Weak};

pub(super) fn spawn(service: &Arc<QuestionService>) {
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        runtime.spawn(watch(Arc::downgrade(service)));
    }
}

async fn watch(weak: Weak<QuestionService>) {
    let Some(service) = weak.upgrade() else {
        return;
    };
    let mut events = Arc::clone(&service.deps.bus).subscribe();
    if let Err(err) = service.deliver_outstanding().await {
        tracing::warn!(%err, "answers left over from before were not delivered");
    }
    drop(service);
    while let Some(event) = events.next().await {
        let Some(service) = weak.upgrade() else {
            break;
        };
        if let Err(err) = react(&service, event).await {
            tracing::warn!(%err, "could not take an agent off its questions");
        }
    }
}

async fn react(service: &QuestionService, event: AppEvent) -> AppResult<()> {
    match event {
        AppEvent::AgentSaved { agent }
            if matches!(
                agent.status(),
                AgentStatus::Stopped | AgentStatus::Failed { .. }
            ) =>
        {
            service.drop_stopped(agent.id()).await
        }
        AppEvent::AgentDeleted { id } => service.drop_removed(id).await,
        AppEvent::TaskSaved { task }
            if matches!(task.status(), TaskStatus::Done | TaskStatus::Cancelled) =>
        {
            service.drop_task(task.project_id(), task.id()).await
        }
        AppEvent::TaskDeleted { id } => service.drop_deleted_task(id).await,
        _ => Ok(()),
    }
}
