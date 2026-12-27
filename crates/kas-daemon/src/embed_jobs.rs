//! Background embedding of pending memory chunks while semantic search is on.

use kas_app::ports::{Embedder, EmbedderStatus};
use kas_app::services::MemoryService;
use kas_app::{AppError, Deps, ResourceGovernor};
use kas_domain::ProjectId;
use kas_embed::SwitchableEmbedder;
use pacing::Pacer;
use progress::Progress;
use std::sync::Arc;
use std::time::{Duration, Instant};
use turns::{TURN_BATCHES, Turns};

const EMBED_INTERVAL: Duration = Duration::from_secs(30);
const EMBED_BATCH: usize = 8;
/// Upper bound on embedding threads; the Resources profile may allow fewer.
const MAX_EMBED_THREADS: u16 = 2;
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
        turns: Turns::default(),
        progress: Progress::default(),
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

/// Embed cycles over every project, with the state carried between them.
struct Pass<'a> {
    memory: &'a MemoryService,
    deps: &'a Deps,
    embedder: &'a SwitchableEmbedder,
    pacer: Pacer<'a>,
    batch_yield: Duration,
    /// Kept between cycles, so a pause or a backoff does not restart at the first project.
    turns: Turns,
    progress: Progress,
    /// Chunks embedded in the current cycle; a cycle that embedded something and drained the
    /// backlog drops the model right away.
    embedded: usize,
}

impl Pass<'_> {
    /// Embeds the projects in turns until a whole round finds nothing left to store.
    async fn embed_all(&mut self) -> Cycle {
        if self.pacer.next_batch().await.is_none() {
            return Cycle::Paused;
        }
        loop {
            if self.turns.round_due() {
                let Some(projects) = crate::memory_jobs::listed_projects(
                    self.deps,
                    "embed job could not list projects",
                )
                .await
                else {
                    return Cycle::Done;
                };
                self.turns
                    .start_round(projects.iter().map(kas_domain::Project::id));
            }
            let Some(project) = self.turns.current() else {
                self.turns.finish();
                return Cycle::Done;
            };
            match self.take_turn(project).await {
                Cycle::Done => {}
                other => return other,
            }
        }
    }

    /// One turn of `project`; whatever progress the publish gap held back goes out at its end.
    async fn take_turn(&mut self, project: ProjectId) -> Cycle {
        let cycle = self.embed_turn(project).await;
        self.progress.flush(self.memory, self.deps, project).await;
        cycle
    }

    /// Embeds up to [`TURN_BATCHES`] batches of `project`. Throttled, it rests at least as long
    /// as each batch ran, so embedding takes at most about half of the gate's threads over time;
    /// fast, the rest is a quarter of the batch time.
    async fn embed_turn(&mut self, project: ProjectId) -> Cycle {
        for _ in 0..TURN_BATCHES {
            let Some(plan) = self.pacer.next_batch().await else {
                return Cycle::Paused;
            };
            let started = Instant::now();
            match self.memory.embed_pending(project, plan.size).await {
                Ok(0) => break,
                Ok(stored) => {
                    self.turns.stored();
                    self.embedded = self.embedded.saturating_add(stored);
                    let ran = started.elapsed();
                    self.progress
                        .batch_stored(self.memory, self.deps, project)
                        .await;
                    tokio::time::sleep(self.batch_yield.max(ran / plan.rest_divisor)).await;
                }
                Err(AppError::NotFound { .. }) => {
                    tracing::debug!(project = %project, "project is gone; leaving it out");
                    break;
                }
                Err(err) => {
                    tracing::warn!(project = %project, error = %err, "embed pending failed");
                    if matches!(self.embedder.status().await, EmbedderStatus::Failed { .. }) {
                        self.turns.postpone();
                        return Cycle::LoadFailed;
                    }
                    self.turns.fail();
                    return Cycle::Done;
                }
            }
        }
        self.turns.end_turn();
        Cycle::Done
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

mod pacing;
mod progress;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_load;
#[cfg(test)]
mod tests_pace;
#[cfg(test)]
mod tests_turns;
mod turns;
