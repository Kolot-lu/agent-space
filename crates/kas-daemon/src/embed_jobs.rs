//! Background embedding of pending memory chunks while semantic search is on.

use kas_app::services::MemoryService;
use kas_app::{AppEvent, Deps};
use kas_domain::ProjectId;
use kas_embed::SwitchableEmbedder;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

const EMBED_INTERVAL: Duration = Duration::from_secs(30);
const EMBED_BATCH: usize = 16;
const PROGRESS_GAP: Duration = Duration::from_secs(1);

/// Starts the embed loop with the production interval.
pub(crate) fn spawn_embed_jobs(
    memory: Arc<MemoryService>,
    deps: Deps,
    embedder: Arc<SwitchableEmbedder>,
) {
    spawn_embed_jobs_with(memory, deps, embedder, EMBED_INTERVAL);
}

/// Starts one task that, while `embedder` is on, embeds pending chunks every `interval`.
pub(crate) fn spawn_embed_jobs_with(
    memory: Arc<MemoryService>,
    deps: Deps,
    embedder: Arc<SwitchableEmbedder>,
    interval: Duration,
) {
    tokio::spawn(run_embed_jobs(memory, deps, embedder, interval));
}

async fn run_embed_jobs(
    memory: Arc<MemoryService>,
    deps: Deps,
    embedder: Arc<SwitchableEmbedder>,
    interval: Duration,
) {
    let mut last_progress = HashMap::new();
    loop {
        if embedder.is_enabled() {
            embed_all(&memory, &deps, &mut last_progress).await;
        }
        tokio::time::sleep(interval).await;
    }
}

async fn embed_all(
    memory: &MemoryService,
    deps: &Deps,
    last_progress: &mut HashMap<ProjectId, Instant>,
) {
    let Some(projects) =
        crate::memory_jobs::listed_projects(deps, "embed job could not list projects").await
    else {
        return;
    };
    for project in projects {
        embed_project(memory, deps, project.id(), last_progress).await;
    }
}

async fn embed_project(
    memory: &MemoryService,
    deps: &Deps,
    project: ProjectId,
    last_progress: &mut HashMap<ProjectId, Instant>,
) {
    loop {
        match memory.embed_pending(project, EMBED_BATCH).await {
            Ok(0) => return,
            Ok(_) => publish_progress(memory, deps, project, last_progress).await,
            Err(err) => {
                tracing::warn!(project = %project, error = %err, "embed pending failed");
                return;
            }
        }
    }
}

async fn publish_progress(
    memory: &MemoryService,
    deps: &Deps,
    project: ProjectId,
    last_progress: &mut HashMap<ProjectId, Instant>,
) {
    let now = Instant::now();
    if last_progress
        .get(&project)
        .is_some_and(|at| now.duration_since(*at) < PROGRESS_GAP)
    {
        return;
    }
    match memory.status(project).await {
        Ok(status) => {
            deps.bus.publish(AppEvent::MemoryIndexProgress {
                project,
                embedded: status.vectors.0,
                total: status.vectors.1,
            });
            last_progress.insert(project, now);
        }
        Err(err) => tracing::warn!(
            project = %project,
            error = %err,
            "embed progress could not read memory status"
        ),
    }
}

#[cfg(test)]
mod tests;
