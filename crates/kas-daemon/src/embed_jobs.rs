//! Background embedding of pending memory chunks while semantic search is on.

use kas_app::ports::{Embedder, EmbedderStatus};
use kas_app::services::MemoryService;
use kas_app::{AppEvent, BackgroundGate, Deps, ResourceGovernor};
use kas_domain::ProjectId;
use kas_embed::SwitchableEmbedder;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

const EMBED_INTERVAL: Duration = Duration::from_secs(30);
const EMBED_BATCH: usize = 16;
const PROGRESS_GAP: Duration = Duration::from_secs(1);
const BATCH_YIELD: Duration = Duration::from_millis(250);
const BACKOFF_BASE: Duration = Duration::from_mins(1);
const BACKOFF_CAP: Duration = Duration::from_hours(1);

/// Timing knobs for the embed loop. Tests pass a short copy.
#[derive(Clone, Copy)]
pub(crate) struct EmbedTiming {
    interval: Duration,
    batch_yield: Duration,
    backoff_base: Duration,
    backoff_cap: Duration,
}

impl EmbedTiming {
    fn production() -> Self {
        Self {
            interval: EMBED_INTERVAL,
            batch_yield: BATCH_YIELD,
            backoff_base: BACKOFF_BASE,
            backoff_cap: BACKOFF_CAP,
        }
    }
}

/// Starts the embed loop with the production interval.
pub(crate) fn spawn_embed_jobs(
    memory: Arc<MemoryService>,
    deps: Deps,
    embedder: Arc<SwitchableEmbedder>,
    governor: Arc<ResourceGovernor>,
) {
    spawn_embed_jobs_with(memory, deps, embedder, governor, EmbedTiming::production());
}

/// Starts one task that, while `embedder` is on, embeds pending chunks every `timing.interval`.
pub(crate) fn spawn_embed_jobs_with(
    memory: Arc<MemoryService>,
    deps: Deps,
    embedder: Arc<SwitchableEmbedder>,
    governor: Arc<ResourceGovernor>,
    timing: EmbedTiming,
) {
    tokio::spawn(run_embed_jobs(memory, deps, embedder, governor, timing));
}

async fn run_embed_jobs(
    memory: Arc<MemoryService>,
    deps: Deps,
    embedder: Arc<SwitchableEmbedder>,
    governor: Arc<ResourceGovernor>,
    timing: EmbedTiming,
) {
    let mut last_progress = HashMap::new();
    let mut backoff = RetryBackoff::new(timing.backoff_base, timing.backoff_cap);
    let mut was_enabled = embedder.is_enabled();
    loop {
        embedder.release_if_idle();
        let enabled = embedder.is_enabled();
        if enabled && !was_enabled {
            backoff.reset();
        }
        was_enabled = enabled;
        if enabled {
            match embed_all(
                &memory,
                &deps,
                &embedder,
                &governor,
                timing.batch_yield,
                &mut last_progress,
            )
            .await
            {
                Cycle::LoadFailed => backoff.fail(),
                Cycle::Done => backoff.reset(),
                Cycle::Paused => {}
            }
        }
        sleep_or_switch(&embedder, backoff.wait(timing.interval)).await;
    }
}

async fn sleep_or_switch(embedder: &SwitchableEmbedder, wait: Duration) {
    let notified = embedder.notified();
    tokio::pin!(notified);
    tokio::select! {
        () = tokio::time::sleep(wait) => {}
        () = &mut notified => {}
    }
}

enum Cycle {
    Done,
    Paused,
    LoadFailed,
}

async fn embed_all(
    memory: &MemoryService,
    deps: &Deps,
    embedder: &SwitchableEmbedder,
    governor: &ResourceGovernor,
    batch_yield: Duration,
    last_progress: &mut HashMap<ProjectId, Instant>,
) -> Cycle {
    if !allow_batch(embedder, governor) {
        return Cycle::Paused;
    }
    let Some(projects) =
        crate::memory_jobs::listed_projects(deps, "embed job could not list projects").await
    else {
        return Cycle::Done;
    };
    for project in projects {
        match embed_project(
            memory,
            deps,
            embedder,
            governor,
            project.id(),
            batch_yield,
            last_progress,
        )
        .await
        {
            Cycle::Done => {}
            other => return other,
        }
    }
    Cycle::Done
}

async fn embed_project(
    memory: &MemoryService,
    deps: &Deps,
    embedder: &SwitchableEmbedder,
    governor: &ResourceGovernor,
    project: ProjectId,
    batch_yield: Duration,
    last_progress: &mut HashMap<ProjectId, Instant>,
) -> Cycle {
    loop {
        if !allow_batch(embedder, governor) {
            return Cycle::Paused;
        }
        match memory.embed_pending(project, EMBED_BATCH).await {
            Ok(0) => return Cycle::Done,
            Ok(_) => {
                publish_progress(memory, deps, project, last_progress).await;
                tokio::time::sleep(batch_yield).await;
            }
            Err(err) => {
                tracing::warn!(project = %project, error = %err, "embed pending failed");
                if matches!(embedder.status().await, EmbedderStatus::Failed { .. }) {
                    return Cycle::LoadFailed;
                }
                return Cycle::Done;
            }
        }
    }
}

fn allow_batch(embedder: &SwitchableEmbedder, governor: &ResourceGovernor) -> bool {
    match governor.background() {
        BackgroundGate::Run { threads } => {
            embedder.set_threads(threads);
            true
        }
        BackgroundGate::Paused { reason } => {
            tracing::debug!(?reason, "embed cycle paused");
            false
        }
    }
}

struct RetryBackoff {
    base: Duration,
    cap: Duration,
    next: Option<Duration>,
}

impl RetryBackoff {
    fn new(base: Duration, cap: Duration) -> Self {
        Self {
            base,
            cap,
            next: None,
        }
    }

    fn fail(&mut self) {
        self.next = Some(match self.next {
            None => self.base,
            Some(current) => current.saturating_mul(2).min(self.cap),
        });
    }

    fn reset(&mut self) {
        self.next = None;
    }

    fn wait(&self, interval: Duration) -> Duration {
        self.next.unwrap_or(interval)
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
mod test_support;
#[cfg(test)]
mod tests;
