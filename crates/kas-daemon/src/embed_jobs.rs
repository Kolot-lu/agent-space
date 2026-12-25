//! Background embedding of pending memory chunks while semantic search is on.

use kas_app::ports::{Embedder, EmbedderStatus};
use kas_app::services::MemoryService;
use kas_app::{AppEvent, Deps, ResourceGovernor};
use kas_domain::ProjectId;
use kas_embed::SwitchableEmbedder;
use pacing::Pacer;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

const EMBED_INTERVAL: Duration = Duration::from_secs(30);
const EMBED_BATCH: usize = 8;
/// Upper bound on embedding threads; the Resources profile may allow fewer.
const MAX_EMBED_THREADS: u16 = 2;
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
    /// Pause before a backed-off loop may speed up again; `None` = production default.
    fast_reentry: Option<Duration>,
}

impl EmbedTiming {
    fn production() -> Self {
        Self {
            interval: EMBED_INTERVAL,
            batch_yield: BATCH_YIELD,
            backoff_base: BACKOFF_BASE,
            backoff_cap: BACKOFF_CAP,
            fast_reentry: None,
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
    let mut backoff = RetryBackoff::new(timing.backoff_base, timing.backoff_cap);
    let mut was_enabled = embedder.is_enabled();
    let mut pass = Pass {
        memory: &memory,
        deps: &deps,
        embedder: &embedder,
        pacer: Pacer::new(&deps, &embedder, &governor, timing.fast_reentry),
        batch_yield: timing.batch_yield,
        last_progress: HashMap::new(),
        embedded: 0,
    };
    loop {
        embedder.release_if_idle();
        let enabled = embedder.is_enabled();
        if enabled && !was_enabled {
            backoff.reset();
        }
        was_enabled = enabled;
        if enabled {
            pass.embedded = 0;
            match pass.embed_all().await {
                Cycle::LoadFailed => backoff.fail(),
                Cycle::Done => {
                    backoff.reset();
                    if pass.embedded > 0 {
                        embedder.release();
                        pass.pacer.model_released();
                    }
                }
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

/// One embed cycle over every project, with the state it carries between cycles.
struct Pass<'a> {
    memory: &'a MemoryService,
    deps: &'a Deps,
    embedder: &'a SwitchableEmbedder,
    pacer: Pacer<'a>,
    batch_yield: Duration,
    last_progress: HashMap<ProjectId, Instant>,
    /// Chunks embedded in the current cycle; a cycle that embedded something and drained the
    /// backlog drops the model right away.
    embedded: usize,
}

impl Pass<'_> {
    async fn embed_all(&mut self) -> Cycle {
        if self.pacer.next_batch().await.is_none() {
            return Cycle::Paused;
        }
        let Some(projects) =
            crate::memory_jobs::listed_projects(self.deps, "embed job could not list projects")
                .await
        else {
            return Cycle::Done;
        };
        for project in projects {
            match self.embed_project(project.id()).await {
                Cycle::Done => {}
                other => return other,
            }
        }
        Cycle::Done
    }

    /// Embeds `project`'s backlog batch by batch. Throttled, it rests at least as long as the
    /// batch ran, so embedding takes at most about half of the gate's threads over time; fast,
    /// the rest is a quarter of the batch time.
    async fn embed_project(&mut self, project: ProjectId) -> Cycle {
        loop {
            let Some(plan) = self.pacer.next_batch().await else {
                return Cycle::Paused;
            };
            let started = Instant::now();
            match self.memory.embed_pending(project, plan.size).await {
                Ok(0) => return Cycle::Done,
                Ok(stored) => {
                    self.embedded = self.embedded.saturating_add(stored);
                    let ran = started.elapsed();
                    publish_progress(self.memory, self.deps, project, &mut self.last_progress)
                        .await;
                    tokio::time::sleep(self.batch_yield.max(ran / plan.rest_divisor)).await;
                }
                Err(err) => {
                    tracing::warn!(project = %project, error = %err, "embed pending failed");
                    if matches!(self.embedder.status().await, EmbedderStatus::Failed { .. }) {
                        return Cycle::LoadFailed;
                    }
                    return Cycle::Done;
                }
            }
        }
    }
}

/// ONNX threads at the throttled pace: the device profile's background threads, at most
/// [`MAX_EMBED_THREADS`].
pub(crate) fn embed_threads(gate_threads: u16) -> u16 {
    gate_threads.clamp(1, MAX_EMBED_THREADS)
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

mod pacing;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_load;
#[cfg(test)]
mod tests_pace;
