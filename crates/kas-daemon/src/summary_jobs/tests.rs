//! Summary loop: paused gate skips work; a running gate saves the summary.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::spawn_summary_jobs_with;
use kas_app::ports::SummaryRepo;
use kas_app::testing::memory::SummaryFixture;
use kas_app::testing::{FakeHostProbe, FakeSettingsRepo, FakeSystemMonitor, auto_governor};
use kas_app::{BackgroundGate, HostProbe, ResourceGovernor};
use kas_domain::ProjectId;
use std::sync::Arc;
use std::time::{Duration, Instant};

async fn fixture() -> SummaryFixture {
    let fx = SummaryFixture::open("SummaryJob").await.expect("fixture");
    fx.save_function("src/lib.rs", "fn alpha()")
        .await
        .expect("file");
    fx.set_hash("src", "hs");
    fx
}

fn running_governor() -> Arc<ResourceGovernor> {
    auto_governor(
        Arc::new(FakeSettingsRepo::new()),
        Arc::new(FakeHostProbe::new()),
    )
}

fn paused_governor() -> (Arc<FakeHostProbe>, Arc<ResourceGovernor>) {
    let probe = Arc::new(FakeHostProbe::new());
    let governor = auto_governor(
        Arc::new(FakeSettingsRepo::new()),
        Arc::clone(&probe) as Arc<dyn kas_app::HostProbe>,
    );
    let mut facts = probe.facts();
    facts.on_battery = Some(true);
    probe.set_facts(facts);
    let _ = governor.on_sample(&FakeSystemMonitor::idle_personal_load(), 0);
    assert!(!matches!(governor.background(), BackgroundGate::Run { .. }));
    (probe, governor)
}

fn spawn_short(fx: &SummaryFixture, governor: Arc<ResourceGovernor>) {
    spawn_summary_jobs_with(
        Arc::clone(&fx.service),
        governor,
        Duration::from_millis(20),
        Duration::from_millis(20),
        Duration::from_millis(40),
    );
}

#[tokio::test]
async fn paused_gate_does_not_summarize() {
    let fx = fixture().await;
    let (_probe, governor) = paused_governor();
    fx.service.request_summary(fx.project, "src");
    spawn_short(&fx, governor);
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert_eq!(fx.fakes.summarizer.paths(), Vec::<String>::new());
    assert!(
        fx.fakes
            .summaries
            .get(fx.project, fx.repo, "src")
            .await
            .expect("get")
            .is_none()
    );
}

#[tokio::test]
async fn running_gate_saves_the_summary() {
    let fx = fixture().await;
    fx.service.request_summary(fx.project, "src");
    spawn_short(&fx, running_governor());
    wait_until_saved(&fx, fx.project).await;
}

#[tokio::test]
async fn permanent_error_calls_the_summarizer_once_and_empties_the_queue() {
    let fx = fixture().await;
    fx.fakes.summarizer.fail_with(kas_app::AppError::Validation(
        "summarizer is not configured".into(),
    ));
    fx.service.request_summary(fx.project, "src");
    spawn_short(&fx, running_governor());
    wait_for_calls(&fx, 1).await;
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert_eq!(fx.fakes.summarizer.calls().len(), 1);
    assert_eq!(fx.service.pending_summaries(), Vec::new());
}

#[tokio::test]
async fn transient_error_retries_three_times_then_drops() {
    let fx = fixture().await;
    fx.fakes
        .summarizer
        .fail_with(kas_app::AppError::Provider("model unavailable".into()));
    fx.service.request_summary(fx.project, "src");
    spawn_short(&fx, running_governor());
    wait_for_calls(&fx, 4).await;
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert_eq!(fx.fakes.summarizer.calls().len(), 4);
    assert_eq!(fx.service.pending_summaries(), Vec::new());
}

async fn wait_until_saved(fx: &SummaryFixture, project: ProjectId) {
    let started = Instant::now();
    loop {
        if fx
            .fakes
            .summaries
            .get(project, fx.repo, "src")
            .await
            .expect("get")
            .is_some()
        {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "summary was not saved"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn wait_for_calls(fx: &SummaryFixture, calls: usize) {
    let started = Instant::now();
    loop {
        if fx.fakes.summarizer.calls().len() >= calls {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "summarizer calls stayed below {calls}"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
