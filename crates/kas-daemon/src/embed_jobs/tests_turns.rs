//! Turn taking between projects with backlogs.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::test_support::{
    Fixture, add_project, fixture_with_embedder, pause_on_battery, personal_governor, spawn_short,
    wait_until_embedded,
};
use kas_app::ResourceGovernor;
use kas_app::ports::{EmbedMode, EmbedModel, Embedder, EmbedderStatus};
use kas_app::testing::{FakeHostProbe, FakeSystemMonitor};
use kas_app::{AppError, AppEvent, AppResult};
use kas_domain::ProjectId;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// Records per extra project: more than one turn at the throttled batch size holds.
const BACKLOG: usize = 48;

type Hook = Box<dyn Fn(usize) + Send + Sync>;

/// Notes which project each batch belongs to. Batches of the first project can be made to fail.
#[derive(Default)]
struct TaggingEmbedder {
    batches: Mutex<Vec<&'static str>>,
    fail_alpha: bool,
    /// Report a failed model after a failed batch, as a load failure does.
    as_load_failure: bool,
    failed: AtomicBool,
    hook: OnceLock<Hook>,
}

impl TaggingEmbedder {
    fn batches(&self) -> Vec<&'static str> {
        self.batches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[async_trait::async_trait]
impl Embedder for TaggingEmbedder {
    fn model(&self) -> EmbedModel {
        EmbedModel {
            id: "tagging-embedder".into(),
            dim: 2,
        }
    }

    async fn status(&self) -> EmbedderStatus {
        if self.failed.load(Ordering::SeqCst) {
            EmbedderStatus::Failed {
                reason: "model load failed".into(),
            }
        } else {
            EmbedderStatus::Ready
        }
    }

    async fn embed(&self, texts: &[String], _mode: EmbedMode) -> AppResult<Vec<Vec<f32>>> {
        let tag = if texts.iter().any(|text| text.contains("alpha")) {
            "alpha"
        } else {
            "beta"
        };
        let count = {
            let mut batches = self.batches.lock().unwrap_or_else(PoisonError::into_inner);
            batches.push(tag);
            batches.len()
        };
        if let Some(hook) = self.hook.get() {
            hook(count);
        }
        let fails = self.fail_alpha && tag == "alpha";
        self.failed
            .store(fails && self.as_load_failure, Ordering::SeqCst);
        if fails {
            return Err(AppError::Provider("batch failed".into()));
        }
        Ok(texts.iter().map(|_| vec![1.0, 0.0]).collect())
    }
}

/// Projects `alpha` then `beta`, both with a backlog; the fixture's own project stays empty.
async fn two_backlogs(embedder: &Arc<TaggingEmbedder>) -> (Fixture, [ProjectId; 2]) {
    let fx = fixture_with_embedder(true, Arc::clone(embedder) as Arc<dyn Embedder>, 0).await;
    let alpha = add_project(&fx, "alpha", BACKLOG).await;
    let beta = add_project(&fx, "beta", BACKLOG).await;
    (fx, [alpha, beta])
}

async fn wait_for_batches(embedder: &TaggingEmbedder, count: usize) {
    let started = Instant::now();
    while embedder.batches().len() < count {
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "timed out, batches: {:?}",
            embedder.batches()
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test]
async fn projects_take_turns_until_both_are_drained() {
    let embedder = Arc::new(TaggingEmbedder::default());
    let (fx, [alpha, beta]) = two_backlogs(&embedder).await;
    spawn_short(&fx, personal_governor().1);
    wait_until_embedded(&fx.memory, alpha, BACKLOG as u64).await;
    wait_until_embedded(&fx.memory, beta, BACKLOG as u64).await;
    let expected = [
        ["alpha"; 4].as_slice(),
        &["beta"; 4],
        &["alpha"; 2],
        &["beta"; 2],
    ]
    .concat();
    assert_eq!(embedder.batches(), expected);
}

#[tokio::test]
async fn a_failing_project_does_not_starve_the_next() {
    for as_load_failure in [false, true] {
        let embedder = Arc::new(TaggingEmbedder {
            fail_alpha: true,
            as_load_failure,
            ..TaggingEmbedder::default()
        });
        let (fx, [_, beta]) = two_backlogs(&embedder).await;
        spawn_short(&fx, personal_governor().1);
        wait_until_embedded(&fx.memory, beta, BACKLOG as u64).await;
    }
}

/// Pauses background work during the batch numbered `at`; the returned closure resumes it.
fn pause_at_batch(embedder: &TaggingEmbedder, at: usize) -> (Arc<ResourceGovernor>, impl Fn()) {
    let (probe, governor) = personal_governor();
    let (hook_probe, hook_governor) = (Arc::clone(&probe), Arc::clone(&governor));
    let _ = embedder.hook.set(Box::new(move |count| {
        if count == at {
            pause_on_battery(&hook_probe, &hook_governor);
        }
    }));
    let resumed = Arc::clone(&governor);
    (governor, move || {
        probe.set_facts(FakeHostProbe::personal_8cpu_16gb());
        let _ = resumed.on_sample(&FakeSystemMonitor::idle_personal_load(), 0);
    })
}

#[tokio::test]
async fn resume_after_a_pause_continues_with_the_project_whose_turn_it_was() {
    let embedder = Arc::new(TaggingEmbedder::default());
    let (fx, _) = two_backlogs(&embedder).await;
    // The sixth batch is the second one of `beta`'s first turn.
    let (governor, resume) = pause_at_batch(&embedder, 6);
    spawn_short(&fx, governor);
    wait_for_batches(&embedder, 6).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(embedder.batches().len(), 6, "paused");
    resume();
    wait_for_batches(&embedder, 7).await;
    assert_eq!(embedder.batches()[6], "beta");
}

#[tokio::test]
async fn a_project_deleted_mid_round_drops_out() {
    let embedder = Arc::new(TaggingEmbedder::default());
    let (fx, [alpha, beta]) = two_backlogs(&embedder).await;
    let (governor, resume) = pause_at_batch(&embedder, 2);
    spawn_short(&fx, governor);
    wait_for_batches(&embedder, 2).await;
    fx.deps.projects.delete(alpha).await.expect("delete");
    resume();
    wait_until_embedded(&fx.memory, beta, BACKLOG as u64).await;
    let alpha_batches = embedder.batches().iter().filter(|t| **t == "alpha").count();
    assert_eq!(alpha_batches, 2);
}

/// The counts of the last progress event of `project`.
fn last_progress(fx: &Fixture, project: ProjectId) -> Option<(u64, u64)> {
    fx.bus
        .published()
        .iter()
        .rev()
        .find_map(|event| match event {
            AppEvent::MemoryIndexProgress {
                project: id,
                embedded,
                total,
            } if *id == project => Some((*embedded, *total)),
            _ => None,
        })
}

#[tokio::test]
async fn the_last_batch_is_published_within_the_gap() {
    let embedder = Arc::new(TaggingEmbedder::default());
    let (fx, projects) = two_backlogs(&embedder).await;
    spawn_short(&fx, personal_governor().1);
    let all = (BACKLOG as u64, BACKLOG as u64);
    let started = Instant::now();
    while projects.iter().any(|p| last_progress(&fx, *p) != Some(all)) {
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "stale progress: {:?}",
            projects.map(|p| last_progress(&fx, p))
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
