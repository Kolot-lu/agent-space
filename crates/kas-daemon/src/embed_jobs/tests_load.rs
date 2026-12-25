//! The embed loop stays light: no work while idle, rests between batches, frees the model.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::test_support::{
    FlakyEmbedder, embed_one_record, fixture_with_embedder, fixture_with_switch, personal_governor,
    recording_switch, spawn_short, wait_until_embedded, wait_until_unloaded,
};
use super::{EMBED_BATCH, MAX_EMBED_THREADS, embed_threads};
use kas_app::ports::Embedder;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

#[tokio::test]
async fn idle_loop_does_no_work_when_nothing_is_pending() {
    let (_seen, loads, switch) = recording_switch(None);
    let fx = fixture_with_switch(switch, 0).await;
    spawn_short(&fx, personal_governor().1);
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(loads.load(Ordering::SeqCst), 0, "model never loaded");
    let slow = Arc::new(FlakyEmbedder::slow(Duration::ZERO));
    let fx = fixture_with_embedder(true, Arc::clone(&slow) as Arc<dyn Embedder>, 0).await;
    spawn_short(&fx, personal_governor().1);
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert!(slow.stamps().is_empty(), "no embed calls while idle");
}

#[tokio::test]
async fn drained_backlog_drops_the_model_without_waiting_for_the_idle_period() {
    let (_fx, _loads, switch) = embed_one_record(None).await;
    wait_until_unloaded(&switch).await;
}

#[tokio::test]
async fn each_batch_is_followed_by_a_rest_as_long_as_the_batch() {
    let run = Duration::from_millis(60);
    let slow = Arc::new(FlakyEmbedder::slow(run));
    let fx = fixture_with_embedder(
        true,
        Arc::clone(&slow) as Arc<dyn Embedder>,
        EMBED_BATCH * 3,
    )
    .await;
    spawn_short(&fx, personal_governor().1);
    wait_until_embedded(
        &fx.memory,
        fx.project,
        u64::try_from(EMBED_BATCH * 3).unwrap(),
    )
    .await;
    let stamps = slow.stamps();
    assert!(stamps.len() >= 3, "{} batches", stamps.len());
    for pair in stamps.windows(2) {
        let gap = pair[1].duration_since(pair[0]);
        assert!(gap + Duration::from_millis(5) >= run * 2, "gap {gap:?}");
    }
}

#[test]
fn embed_threads_stay_under_the_profile_and_the_cap() {
    assert_eq!(embed_threads(1), 1);
    assert_eq!(embed_threads(0), 1);
    assert_eq!(embed_threads(8), MAX_EMBED_THREADS);
    assert_eq!(embed_threads(MAX_EMBED_THREADS), MAX_EMBED_THREADS);
}
