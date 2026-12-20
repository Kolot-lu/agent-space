//! Keep plan search chunks current when the plan or a task changes.

use kas_app::services::MemoryService;
use kas_app::{AppEvent, Deps, EventStream};
use kas_domain::ProjectId;
use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::Notify;

/// Starts the plan-index listener. Indexes every project once, then on plan and task events.
pub(crate) fn spawn_plan_index_jobs(memory: Arc<MemoryService>, deps: Deps) {
    let Ok(handle) = tokio::runtime::Handle::try_current() else {
        return;
    };
    handle.spawn(run_plan_index_jobs(memory, deps));
}

async fn run_plan_index_jobs(memory: Arc<MemoryService>, deps: Deps) {
    let queue = Arc::new(IndexQueue::new());
    let mut stream = deps.bus.subscribe();
    queue_all_projects(&deps, &queue).await;
    loop {
        tokio::select! {
            event = EventStream::next(stream.as_mut()) => {
                let Some(event) = event else {
                    return;
                };
                note_event(&deps, &queue, event).await;
            }
            () = queue.notify.notified() => {
                drain_queue(&memory, &queue).await;
            }
        }
    }
}

struct IndexQueue {
    pending: Mutex<HashSet<ProjectId>>,
    notify: Notify,
}

impl IndexQueue {
    fn new() -> Self {
        Self {
            pending: Mutex::new(HashSet::new()),
            notify: Notify::new(),
        }
    }

    fn push(&self, project: ProjectId) {
        lock(&self.pending).insert(project);
        self.notify.notify_one();
    }

    fn take(&self) -> Vec<ProjectId> {
        lock(&self.pending).drain().collect()
    }
}

async fn queue_all_projects(deps: &Deps, queue: &IndexQueue) {
    match deps.projects.list().await {
        Ok(projects) => {
            for project in projects {
                queue.push(project.id());
            }
        }
        Err(err) => tracing::warn!(error = %err, "plan index could not list projects"),
    }
}

async fn note_event(deps: &Deps, queue: &IndexQueue, event: AppEvent) {
    match event {
        AppEvent::PlanChanged { project } => queue.push(project),
        AppEvent::TaskSaved { task } => queue.push(task.project_id()),
        AppEvent::TaskDeleted { .. } => queue_all_projects(deps, queue).await,
        _ => {}
    }
}

async fn drain_queue(memory: &MemoryService, queue: &IndexQueue) {
    for project in queue.take() {
        if let Err(err) = memory.index_plan(project).await {
            tracing::warn!(project = %project, error = %err, "plan index failed");
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
