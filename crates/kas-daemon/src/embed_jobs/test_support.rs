//! Shared fixtures for embed-job tests.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::{EmbedTiming, spawn_embed_jobs_with};
use kas_app::ports::{EmbedMode, EmbedModel, Embedder, EmbedderStatus};
use kas_app::services::MemoryService;
use kas_app::testing::{
    FakeHostProbe, FakeSettingsRepo, MemoryFakes, RecordingEventBus, auto_governor,
    rejecting_memory_deps,
};
use kas_app::{AppError, AppResult, BackgroundGate, EventBus, ResourceGovernor};
use kas_domain::{MemoryKind, NewRecord, ProjectId, Sender};
use kas_embed::{LocalEmbedder, SwitchableEmbedder};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
pub(super) struct Fixture {
    pub memory: Arc<MemoryService>,
    pub project: ProjectId,
    pub bus: Arc<RecordingEventBus>,
    pub switch: Arc<SwitchableEmbedder>,
    pub deps: kas_app::Deps,
}

pub(super) async fn fixture(enabled: bool) -> Fixture {
    fixture_with_records(enabled, 1).await
}

pub(super) async fn fixture_with_records(enabled: bool, records: usize) -> Fixture {
    let fakes = MemoryFakes::new();
    let inner = Arc::clone(&fakes.embedder) as Arc<dyn Embedder>;
    fixture_with_embedder(enabled, inner, records).await
}

pub(super) async fn fixture_with_embedder(
    enabled: bool,
    inner: Arc<dyn Embedder>,
    records: usize,
) -> Fixture {
    let switch = Arc::new(SwitchableEmbedder::new(inner, enabled));
    fixture_with_switch(switch, records).await
}

pub(super) async fn fixture_with_switch(
    switch: Arc<SwitchableEmbedder>,
    records: usize,
) -> Fixture {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = rejecting_memory_deps(Arc::clone(&bus) as Arc<dyn EventBus>);
    let fakes = MemoryFakes::new();
    let mut memory_deps = fakes.deps();
    memory_deps.embedder = Arc::clone(&switch) as Arc<dyn Embedder>;
    let memory = Arc::new(MemoryService::new(deps.clone(), memory_deps));
    let (project, _) = crate::memory_jobs::save_named_project(&deps, "EmbedJob", "embed-job-repo")
        .await
        .expect("save");
    remember_n(&memory, project, "embed this", records).await;
    Fixture {
        memory,
        project,
        bus,
        switch,
        deps,
    }
}

/// Adds another project with `records` pending records whose text carries `tag`.
pub(super) async fn add_project(fx: &Fixture, tag: &str, records: usize) -> ProjectId {
    let (project, _) = crate::memory_jobs::save_named_project(&fx.deps, tag, tag)
        .await
        .expect("save");
    remember_n(&fx.memory, project, tag, records).await;
    project
}

pub(super) async fn remember_n(
    memory: &MemoryService,
    project: ProjectId,
    tag: &str,
    records: usize,
) {
    for index in 0..records {
        memory
            .remember(
                project,
                Sender::User,
                NewRecord {
                    kind: MemoryKind::Fact,
                    title: format!("Needle {index}"),
                    body: format!("{tag} chunk {index}"),
                    tags: Vec::new(),
                    links: Vec::new(),
                },
            )
            .await
            .expect("remember");
    }
}

pub(super) async fn started(enabled: bool) -> Fixture {
    let fx = fixture(enabled).await;
    spawn_short(&fx, personal_governor().1);
    fx
}

pub(super) async fn assert_still_unembedded(fx: &Fixture) {
    tokio::time::sleep(Duration::from_millis(80)).await;
    let status = fx.memory.status(fx.project).await.expect("status");
    assert_eq!(status.vectors, (0, 1));
}

pub(super) async fn flaky_fixture(fails: usize) -> (Arc<FlakyEmbedder>, Fixture) {
    let flaky = Arc::new(FlakyEmbedder::new(fails));
    let fx = fixture_with_embedder(true, Arc::clone(&flaky) as Arc<dyn Embedder>, 1).await;
    (flaky, fx)
}

pub(super) fn recording_switch(
    idle: Option<Duration>,
) -> (Arc<AtomicUsize>, Arc<AtomicUsize>, Arc<SwitchableEmbedder>) {
    let seen = Arc::new(AtomicUsize::new(0));
    let loads = Arc::new(AtomicUsize::new(0));
    let mut local = LocalEmbedder::recording_for_tests(Arc::clone(&seen), Arc::clone(&loads));
    if let Some(idle) = idle {
        local = local.with_idle(idle);
    }
    let switch = Arc::new(SwitchableEmbedder::from_local(Arc::new(local), true));
    (seen, loads, switch)
}

pub(super) fn spawn_short(fx: &Fixture, governor: Arc<ResourceGovernor>) {
    spawn_timed(fx, governor, short_timing());
}

pub(super) fn spawn_timed(fx: &Fixture, governor: Arc<ResourceGovernor>, timing: EmbedTiming) {
    spawn_embed_jobs_with(
        Arc::clone(&fx.memory),
        fx.deps.clone(),
        Arc::clone(&fx.switch),
        governor,
        timing,
    );
}

pub(super) fn short_timing() -> EmbedTiming {
    EmbedTiming {
        interval: Duration::from_millis(20),
        batch_yield: Duration::from_millis(5),
        backoff_base: Duration::from_millis(40),
        backoff_cap: Duration::from_millis(200),
        fast_reentry: Some(Duration::from_millis(30)),
    }
}

pub(super) fn personal_governor() -> (Arc<FakeHostProbe>, Arc<ResourceGovernor>) {
    let probe = Arc::new(FakeHostProbe::new());
    let settings = Arc::new(FakeSettingsRepo::new());
    let governor = auto_governor(
        settings as Arc<dyn kas_app::SettingsRepo>,
        Arc::clone(&probe) as Arc<dyn kas_app::HostProbe>,
    );
    (probe, governor)
}

pub(super) fn pause_on_battery(probe: &FakeHostProbe, governor: &ResourceGovernor) {
    let mut facts = FakeHostProbe::personal_8cpu_16gb();
    facts.on_battery = Some(true);
    probe.set_facts(facts);
    let _ = governor.on_sample(
        &kas_app::testing::FakeSystemMonitor::idle_personal_load(),
        0,
    );
    assert!(matches!(
        governor.background(),
        BackgroundGate::Paused { .. }
    ));
}

pub(super) async fn wait_until_embedded(memory: &MemoryService, project: ProjectId, embedded: u64) {
    wait_until_at_least(memory, project, embedded).await;
    let status = memory.status(project).await.expect("status");
    assert_eq!(status.vectors.0, embedded);
}

pub(super) async fn wait_until_at_least(memory: &MemoryService, project: ProjectId, embedded: u64) {
    let started = Instant::now();
    loop {
        let status = memory.status(project).await.expect("status");
        if status.vectors.0 >= embedded {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "timed out waiting for embedded {embedded}, got {:?}",
            status.vectors
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Starts the loop over one record with a recording switch; returns once it is embedded.
pub(super) async fn embed_one_record(
    idle: Option<Duration>,
) -> (Fixture, Arc<AtomicUsize>, Arc<SwitchableEmbedder>) {
    let (_seen, loads, switch) = recording_switch(idle);
    let fx = fixture_with_switch(Arc::clone(&switch), 1).await;
    spawn_short(&fx, personal_governor().1);
    wait_until_embedded(&fx.memory, fx.project, 1).await;
    assert_eq!(loads.load(Ordering::SeqCst), 1);
    (fx, loads, switch)
}

pub(super) async fn wait_until_unloaded(switch: &SwitchableEmbedder) {
    let started = Instant::now();
    while switch.is_loaded() {
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "model stayed loaded"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

pub(super) struct FlakyEmbedder {
    fails_left: AtomicUsize,
    failed: AtomicUsize,
    stamps: Mutex<Vec<Instant>>,
    /// How long each call takes.
    run: Duration,
}

impl FlakyEmbedder {
    pub(super) fn new(fails: usize) -> Self {
        Self {
            fails_left: AtomicUsize::new(fails),
            failed: AtomicUsize::new(0),
            stamps: Mutex::new(Vec::new()),
            run: Duration::ZERO,
        }
    }

    /// Never fails; every call takes `run`.
    pub(super) fn slow(run: Duration) -> Self {
        Self {
            run,
            ..Self::new(0)
        }
    }

    pub(super) fn allow_success(&self) {
        self.fails_left.store(0, Ordering::SeqCst);
        self.failed.store(0, Ordering::SeqCst);
    }

    pub(super) fn stamps(&self) -> Vec<Instant> {
        self.stamps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn calls(&self) -> usize {
        self.stamps().len()
    }
}

#[async_trait::async_trait]
impl Embedder for FlakyEmbedder {
    fn model(&self) -> EmbedModel {
        EmbedModel {
            id: "flaky-embedder".into(),
            dim: 2,
        }
    }

    async fn status(&self) -> EmbedderStatus {
        if self.failed.load(Ordering::SeqCst) > 0 {
            EmbedderStatus::Failed {
                reason: "model download failed".into(),
            }
        } else {
            EmbedderStatus::Ready
        }
    }

    async fn embed(&self, texts: &[String], _mode: EmbedMode) -> AppResult<Vec<Vec<f32>>> {
        self.stamps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(Instant::now());
        tokio::time::sleep(self.run).await;
        if self.fails_left.load(Ordering::SeqCst) > 0 {
            self.fails_left.fetch_sub(1, Ordering::SeqCst);
            self.failed.store(1, Ordering::SeqCst);
            return Err(AppError::Provider("model download failed".into()));
        }
        self.failed.store(0, Ordering::SeqCst);
        Ok(texts.iter().map(|_| vec![1.0, 0.0]).collect())
    }
}

pub(super) async fn wait_until_calls(flaky: &FlakyEmbedder, calls: usize) {
    let started = Instant::now();
    loop {
        if flaky.calls() >= calls {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "timed out waiting for {calls} embed calls"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
