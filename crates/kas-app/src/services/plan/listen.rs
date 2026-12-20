//! Subscribe to task events and emit [`crate::AppEvent::PlanChanged`] on linked status changes.

use super::lock;
use super::service::PlanService;
use super::throttle::PlanThrottle;
use crate::{AppEvent, Deps};
use kas_domain::{ProjectId, Task, TaskId, TaskStatus};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub(super) struct SeenTask {
    status: TaskStatus,
    linked: bool,
    project: ProjectId,
}

pub(super) fn spawn(service: &PlanService) {
    let Ok(handle) = tokio::runtime::Handle::try_current() else {
        return;
    };
    let deps = service.deps.clone();
    let throttle = Arc::clone(&service.throttle);
    let seen = Arc::clone(&service.seen);
    handle.spawn(async move {
        listen_task_events(deps, throttle, seen).await;
    });
}

async fn listen_task_events(
    deps: Deps,
    throttle: Arc<PlanThrottle>,
    seen: Arc<Mutex<HashMap<TaskId, SeenTask>>>,
) {
    let mut stream = deps.bus.subscribe();
    while let Some(event) = stream.next().await {
        match event {
            AppEvent::TaskSaved { task } => note_task(&throttle, &seen, &task),
            AppEvent::TaskDeleted { id } => {
                if let Some(prev) = lock(&seen).remove(&id)
                    && prev.linked
                {
                    throttle.notify(prev.project);
                }
            }
            _ => {}
        }
    }
}

fn note_task(throttle: &Arc<PlanThrottle>, seen: &Mutex<HashMap<TaskId, SeenTask>>, task: &Task) {
    let linked = !task.nodes().is_empty() || task.phase_id().is_some();
    let current = SeenTask {
        status: task.status().clone(),
        linked,
        project: task.project_id(),
    };
    let previous = lock(seen).insert(task.id(), current);
    let first_linked = previous.is_none() && linked;
    let status_changed = previous
        .as_ref()
        .is_some_and(|prev| prev.status != *task.status());
    if first_linked || (linked && status_changed) {
        throttle.notify(task.project_id());
    }
}
