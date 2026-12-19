//! Idle unload and loader thread-count tests.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::LocalModel;
use super::tests::{LoadProbe, embedder_with};
use kas_app::ports::{EmbedMode, Embedder, EmbedderStatus};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

#[tokio::test]
async fn loader_receives_thread_count_set_before_load() {
    let probe = Arc::new(LoadProbe::new(0));
    let embedder = embedder_with(&probe, LocalModel::EmbeddingGemma300M);
    embedder.set_threads(3);
    embedder
        .embed(&["threads".into()], EmbedMode::Document)
        .await
        .expect("embed");
    assert_eq!(probe.loads.load(Ordering::SeqCst), 1);
    assert_eq!(probe.last_threads.load(Ordering::SeqCst), 3);
}

fn idle_embedder(probe: &Arc<LoadProbe>) -> super::LocalEmbedder {
    embedder_with(probe, LocalModel::EmbeddingGemma300M).with_idle(Duration::from_millis(40))
}

#[tokio::test]
async fn loaded_model_keeps_threads_until_reload() {
    let probe = Arc::new(LoadProbe::new(0));
    let embedder = idle_embedder(&probe);
    embedder.set_threads(2);
    embedder
        .embed(&["first".into()], EmbedMode::Document)
        .await
        .expect("first embed");
    embedder.set_threads(5);
    embedder
        .embed(&["second".into()], EmbedMode::Document)
        .await
        .expect("second embed");
    assert_eq!(probe.loads.load(Ordering::SeqCst), 1);
    assert_eq!(probe.last_threads.load(Ordering::SeqCst), 2);
    tokio::time::sleep(Duration::from_millis(80)).await;
    embedder
        .embed(&["third".into()], EmbedMode::Document)
        .await
        .expect("reload embed");
    assert_eq!(probe.loads.load(Ordering::SeqCst), 2);
    assert_eq!(probe.last_threads.load(Ordering::SeqCst), 5);
    assert_eq!(embedder.status().await, EmbedderStatus::Ready);
}

#[tokio::test]
async fn idle_unload_reloads_and_keeps_ready() {
    let probe = Arc::new(LoadProbe::new(0));
    let embedder = idle_embedder(&probe);
    embedder
        .embed(&["once".into()], EmbedMode::Document)
        .await
        .expect("embed");
    assert_eq!(probe.loads.load(Ordering::SeqCst), 1);
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert!(embedder.is_loaded());
    embedder.release_if_idle();
    assert!(!embedder.is_loaded());
    assert_eq!(embedder.status().await, EmbedderStatus::Ready);
    embedder
        .embed(&["again".into()], EmbedMode::Document)
        .await
        .expect("reload");
    assert_eq!(probe.loads.load(Ordering::SeqCst), 2);
    assert_eq!(embedder.status().await, EmbedderStatus::Ready);
}
