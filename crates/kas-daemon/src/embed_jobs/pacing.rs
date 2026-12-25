//! Per-batch pace of the embed loop: throttled by default, faster while the machine is idle.

use super::{EMBED_BATCH, embed_threads};
use kas_app::{BackgroundGate, Deps, IndexPace, ResourceGovernor, is_busy_status};
use kas_embed::SwitchableEmbedder;
use std::time::{Duration, Instant};

/// Chunks per batch at the fast pace.
const FAST_BATCH: usize = 32;
/// How long the loop stays throttled after backing off before it may speed up again.
const FAST_REENTRY: Duration = Duration::from_secs(20);

/// What to run for the next batch.
pub(super) struct BatchPlan {
    pub(super) size: usize,
    /// Rest after a batch is `ran / rest_divisor`, at least the loop's minimum yield.
    pub(super) rest_divisor: u32,
}

/// Decides, before every batch, whether embedding may run and how hard.
pub(super) struct Pacer<'a> {
    deps: &'a Deps,
    embedder: &'a SwitchableEmbedder,
    governor: &'a ResourceGovernor,
    reentry: Duration,
    applied_threads: Option<u16>,
    last_pace: IndexPace,
    backed_off_at: Option<Instant>,
}

impl<'a> Pacer<'a> {
    pub(super) fn new(
        deps: &'a Deps,
        embedder: &'a SwitchableEmbedder,
        governor: &'a ResourceGovernor,
        reentry: Option<Duration>,
    ) -> Self {
        Self {
            deps,
            embedder,
            governor,
            reentry: reentry.unwrap_or(FAST_REENTRY),
            applied_threads: None,
            last_pace: IndexPace::Throttled,
            backed_off_at: None,
        }
    }

    /// The model was dropped, so the next load takes the thread count set then.
    pub(super) fn model_released(&mut self) {
        self.applied_threads = None;
    }

    /// Returns the next batch's parameters, or `None` while background work is paused.
    pub(super) async fn next_batch(&mut self) -> Option<BatchPlan> {
        let gate_threads = match self.governor.background() {
            BackgroundGate::Run { threads } => threads,
            BackgroundGate::Paused { reason } => {
                tracing::debug!(?reason, "embed cycle paused");
                return None;
            }
        };
        let busy = self.busy_agents().await;
        let may_speed_up = self
            .backed_off_at
            .is_none_or(|at| at.elapsed() >= self.reentry);
        let plan = self.governor.plan_indexing(busy, may_speed_up);
        if let (IndexPace::Fast, Some(threads)) = (plan.pace, plan.fast_threads) {
            self.backed_off_at = None;
            self.last_pace = IndexPace::Fast;
            self.apply_threads(threads);
            return Some(BatchPlan {
                size: FAST_BATCH,
                rest_divisor: 4,
            });
        }
        if self.last_pace == IndexPace::Fast {
            self.backed_off_at = Some(Instant::now());
        }
        self.last_pace = IndexPace::Throttled;
        self.apply_threads(embed_threads(gate_threads));
        Some(BatchPlan {
            size: EMBED_BATCH,
            rest_divisor: 1,
        })
    }

    /// A loaded model keeps the thread count it started with, so a change reloads it.
    fn apply_threads(&mut self, threads: u16) {
        self.embedder.set_threads(threads);
        if self
            .applied_threads
            .is_some_and(|applied| applied != threads)
        {
            self.embedder.release();
        }
        self.applied_threads = Some(threads);
    }

    /// Agents with a running turn in any project; counts one when the list is unavailable.
    async fn busy_agents(&self) -> u32 {
        let Ok(projects) = self.deps.projects.list().await else {
            return 1;
        };
        let mut busy = 0u32;
        for project in projects {
            let Ok(agents) = self.deps.agents.list_by_project(project.id()).await else {
                return 1;
            };
            let running = agents.iter().filter(|a| is_busy_status(a.status())).count();
            busy = busy.saturating_add(u32::try_from(running).unwrap_or(u32::MAX));
        }
        busy
    }
}
