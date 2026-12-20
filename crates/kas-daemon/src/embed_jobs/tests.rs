#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::EmbedTiming;
use super::test_support::{
    assert_still_unembedded, fixture, fixture_with_records, fixture_with_switch, flaky_fixture,
    pause_on_battery, personal_governor, recording_switch, short_timing, spawn_short, spawn_timed,
    started, wait_until_at_least, wait_until_calls, wait_until_embedded,
};
use kas_app::ports::EmbedderStatus;
use kas_app::{AppEvent, BackgroundGate};
use kas_embed::SwitchableEmbedder;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

#[tokio::test]
async fn off_embeds_nothing() {
    let fx = started(false).await;
    assert_still_unembedded(&fx).await;
    let status = fx.memory.status(fx.project).await.expect("status");
    assert_eq!(status.embedder, EmbedderStatus::Disabled);
}

#[tokio::test]
async fn on_embeds_until_coverage_and_publishes_progress() {
    let fx = started(true).await;
    wait_until_embedded(&fx.memory, fx.project, 1).await;
    let published = fx.bus.published();
    assert!(
        published.iter().any(|event| matches!(
            event,
            AppEvent::MemoryIndexProgress {
                project: id,
                embedded: 1,
                total: 1,
            } if *id == fx.project
        )),
        "expected MemoryIndexProgress, got {published:?}"
    );
}

#[tokio::test]
async fn paused_gate_embeds_nothing() {
    let fx = fixture(true).await;
    let (probe, governor) = personal_governor();
    pause_on_battery(&probe, &governor);
    spawn_short(&fx, governor);
    assert_still_unembedded(&fx).await;
}

#[tokio::test]
async fn gate_pause_mid_run_stops_after_current_batch() {
    let fx = fixture_with_records(true, 20).await;
    let (probe, governor) = personal_governor();
    spawn_timed(
        &fx,
        Arc::clone(&governor),
        EmbedTiming {
            batch_yield: Duration::from_millis(250),
            ..short_timing()
        },
    );
    wait_until_at_least(&fx.memory, fx.project, 16).await;
    pause_on_battery(&probe, &governor);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let status = fx.memory.status(fx.project).await.expect("status");
    assert_eq!(status.vectors.1, 20);
    assert!(
        status.vectors.0 < 20,
        "paused gate should stop remaining batches, got {:?}",
        status.vectors
    );
}

#[tokio::test]
async fn failing_embedder_retries_with_growing_delays_then_resets() {
    let (flaky, fx) = flaky_fixture(2).await;
    spawn_timed(
        &fx,
        personal_governor().1,
        EmbedTiming {
            interval: Duration::from_millis(15),
            batch_yield: Duration::from_millis(1),
            ..short_timing()
        },
    );
    wait_until_embedded(&fx.memory, fx.project, 1).await;
    let stamps = flaky.stamps();
    assert!(stamps.len() >= 3, "expected retries, got {stamps:?}");
    let first_gap = stamps[1].duration_since(stamps[0]);
    let second_gap = stamps[2].duration_since(stamps[1]);
    assert!(
        first_gap >= Duration::from_millis(30),
        "first retry gap {first_gap:?}"
    );
    assert!(
        second_gap >= Duration::from_millis(60),
        "second retry gap {second_gap:?}"
    );
}

#[tokio::test]
async fn switch_off_and_on_resets_backoff() {
    let (flaky, fx) = flaky_fixture(8).await;
    spawn_timed(
        &fx,
        personal_governor().1,
        EmbedTiming {
            batch_yield: Duration::from_millis(1),
            backoff_base: Duration::from_millis(300),
            backoff_cap: Duration::from_millis(400),
            ..short_timing()
        },
    );
    wait_until_calls(&flaky, 1).await;
    fx.switch.set_enabled(false);
    tokio::time::sleep(Duration::from_millis(40)).await;
    flaky.allow_success();
    fx.switch.set_enabled(true);
    wait_until_embedded(&fx.memory, fx.project, 1).await;
}

#[tokio::test]
async fn loader_receives_thread_count_from_the_gate() {
    let (seen, _loads, switch) = recording_switch(None);
    let fx = fixture_with_switch(switch, 1).await;
    let governor = personal_governor().1;
    let expected = match governor.background() {
        BackgroundGate::Run { threads } => usize::from(threads),
        BackgroundGate::Paused { reason } => {
            panic!("expected a running gate, got {reason:?}")
        }
    };
    spawn_short(&fx, governor);
    wait_until_embedded(&fx.memory, fx.project, 1).await;
    assert_eq!(seen.load(Ordering::SeqCst), expected);
}

#[tokio::test]
async fn idle_cycle_with_nothing_to_embed_drops_the_model() {
    let (_seen, loads, switch) = recording_switch(Some(Duration::from_millis(40)));
    let fx = fixture_with_switch(Arc::clone(&switch), 1).await;
    spawn_short(&fx, personal_governor().1);
    wait_until_embedded(&fx.memory, fx.project, 1).await;
    assert_eq!(loads.load(Ordering::SeqCst), 1);
    // No `is_loaded()` check here: on a slow runner the idle timer may already have dropped the model.
    tokio::time::sleep(Duration::from_millis(80)).await;
    wait_until_unloaded(&switch).await;
    fx.memory
        .remember(
            fx.project,
            kas_domain::Sender::User,
            kas_domain::NewRecord {
                kind: kas_domain::MemoryKind::Fact,
                title: "Second".into(),
                body: "embed after idle".into(),
                tags: Vec::new(),
                links: Vec::new(),
            },
        )
        .await
        .expect("remember");
    wait_until_embedded(&fx.memory, fx.project, 2).await;
    assert_eq!(loads.load(Ordering::SeqCst), 2);
}

async fn wait_until_unloaded(switch: &SwitchableEmbedder) {
    let started = std::time::Instant::now();
    loop {
        if !switch.is_loaded() {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "model stayed loaded after the idle period"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
