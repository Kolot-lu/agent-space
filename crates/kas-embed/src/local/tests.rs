//! Local embedder tests with a fake [`TextModel`].

use super::{LocalEmbedder, LocalEmbedderConfig, LocalModel};
use crate::error::{EmbedError, local_error};
use crate::model::TextModel;
use kas_app::ports::{EmbedMode, Embedder, EmbedderStatus};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub(super) struct FakeModel {
    dim: usize,
    fail: Mutex<bool>,
    seen: Mutex<Vec<String>>,
    batches: Mutex<Vec<usize>>,
}

impl FakeModel {
    fn new(dim: usize) -> Self {
        Self {
            dim,
            fail: Mutex::new(false),
            seen: Mutex::new(Vec::new()),
            batches: Mutex::new(Vec::new()),
        }
    }
}

impl TextModel for FakeModel {
    fn embed(&self, texts: Vec<String>) -> Result<Vec<Vec<f32>>, EmbedError> {
        if *self
            .fail
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            return Err(local_error("fake embed failed"));
        }
        self.batches
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(texts.len());
        self.seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .extend(texts.iter().cloned());
        Ok(texts
            .iter()
            .map(|_text| {
                let mut vector = vec![0.0; self.dim];
                if let Some(first) = vector.first_mut() {
                    *first = 2.0;
                }
                if let Some(second) = vector.get_mut(1) {
                    *second = 1.0;
                }
                vector
            })
            .collect())
    }
}

pub(super) struct LoadProbe {
    pub(super) loads: AtomicUsize,
    fail_times: AtomicUsize,
    pub(super) delay_ms: u64,
    pub(super) last_threads: AtomicUsize,
    pub(super) model: Arc<FakeModel>,
}

impl LoadProbe {
    pub(super) fn new(fail_times: usize) -> Self {
        Self {
            loads: AtomicUsize::new(0),
            fail_times: AtomicUsize::new(fail_times),
            delay_ms: 0,
            last_threads: AtomicUsize::new(0),
            model: Arc::new(FakeModel::new(768)),
        }
    }
}

pub(super) fn embedder_with(probe: &Arc<LoadProbe>, model: LocalModel) -> LocalEmbedder {
    let cache_dir = std::env::temp_dir().join("kas-embed-test-cache");
    let loader_probe = Arc::clone(probe);
    LocalEmbedder::with_loader(
        LocalEmbedderConfig {
            cache_dir,
            model,
            threads: 4,
        },
        Arc::new(move |threads| {
            loader_probe.loads.fetch_add(1, Ordering::SeqCst);
            loader_probe.last_threads.store(threads, Ordering::SeqCst);
            if loader_probe.delay_ms > 0 {
                std::thread::sleep(Duration::from_millis(loader_probe.delay_ms));
            }
            let remaining = loader_probe.fail_times.load(Ordering::SeqCst);
            if remaining > 0 {
                loader_probe.fail_times.fetch_sub(1, Ordering::SeqCst);
                return Err(local_error("fake load failed"));
            }
            Ok(Arc::clone(&loader_probe.model) as Arc<dyn TextModel>)
        }),
    )
}

#[test]
fn download_bytes_match_the_documented_hub_sizes() {
    assert_eq!(
        LocalModel::EmbeddingGemma300M.download_bytes(),
        1_256_483_589
    );
    assert_eq!(LocalModel::JinaCodeV2Base.download_bytes(), 644_080_771);
    assert_eq!(
        LocalModel::EmbeddingGemma300M.display_name(),
        "EmbeddingGemma 300M"
    );
}

#[tokio::test]
async fn prepare_retries_after_a_failed_load() {
    let probe = Arc::new(LoadProbe::new(1));
    let embedder = embedder_with(&probe, LocalModel::EmbeddingGemma300M);
    assert!(embedder.prepare().await.is_err());
    assert!(matches!(
        embedder.status().await,
        EmbedderStatus::Failed { .. }
    ));
    assert_reloaded_ready(&embedder, &probe).await;
}

#[tokio::test]
async fn progress_hook_sees_downloading_then_ready() {
    let mut probe = LoadProbe::new(0);
    probe.delay_ms = 80;
    let probe = Arc::new(probe);
    let embedder = embedder_with(&probe, LocalModel::EmbeddingGemma300M);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&seen);
    embedder.set_progress_hook(Arc::new(move |status| {
        captured
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(status);
    }));
    embedder.prepare().await.expect("prepare");
    let samples = seen
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    assert!(
        samples
            .iter()
            .any(|status| matches!(status, EmbedderStatus::Downloading { .. }))
    );
    assert_eq!(samples.last(), Some(&EmbedderStatus::Ready));
}

#[tokio::test]
async fn new_does_not_load() {
    let probe = Arc::new(LoadProbe::new(0));
    let embedder = embedder_with(&probe, LocalModel::EmbeddingGemma300M);
    assert_eq!(probe.loads.load(Ordering::SeqCst), 0);
    assert_eq!(embedder.status().await, EmbedderStatus::NotDownloaded);
}

#[tokio::test]
async fn status_is_downloading_during_first_load() {
    let mut probe = LoadProbe::new(0);
    probe.delay_ms = 80;
    let probe = Arc::new(probe);
    let embedder = Arc::new(embedder_with(&probe, LocalModel::EmbeddingGemma300M));
    let running = {
        let embedder = Arc::clone(&embedder);
        tokio::spawn(async move { embedder.embed(&["wait".into()], EmbedMode::Document).await })
    };
    let mut saw_downloading = false;
    for _ in 0..40 {
        if matches!(embedder.status().await, EmbedderStatus::Downloading { .. }) {
            saw_downloading = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(saw_downloading);
    let finished = running.await;
    assert!(matches!(finished, Ok(Ok(_))));
    assert_eq!(embedder.status().await, EmbedderStatus::Ready);
}

#[tokio::test]
async fn first_embed_loads_once_for_concurrent_callers() {
    let mut probe = LoadProbe::new(0);
    probe.delay_ms = 40;
    let probe = Arc::new(probe);
    let embedder = Arc::new(embedder_with(&probe, LocalModel::EmbeddingGemma300M));
    let first = {
        let embedder = Arc::clone(&embedder);
        tokio::spawn(async move { embedder.embed(&["alpha".into()], EmbedMode::Document).await })
    };
    let second = {
        let embedder = Arc::clone(&embedder);
        tokio::spawn(async move { embedder.embed(&["beta".into()], EmbedMode::Query).await })
    };
    let first = first.await;
    let second = second.await;
    assert!(first.is_ok());
    assert!(second.is_ok());
    if let (Ok(Ok(_)), Ok(Ok(_))) = (first, second) {
        assert_eq!(probe.loads.load(Ordering::SeqCst), 1);
        assert_eq!(embedder.status().await, EmbedderStatus::Ready);
    }
}

#[tokio::test]
async fn prefixes_batches_and_normalises() {
    let probe = Arc::new(LoadProbe::new(0));
    let embedder = embedder_with(&probe, LocalModel::EmbeddingGemma300M);
    let texts: Vec<String> = (0..18).map(|index| format!("t{index}")).collect();
    let vectors = embedder
        .embed(&texts, EmbedMode::Document)
        .await
        .expect("local batch embed");
    assert_eq!(vectors.len(), 18);
    let batches = probe
        .model
        .batches
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    assert_eq!(batches, vec![8, 8, 2]);
    let seen = probe
        .model
        .seen
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    assert_eq!(seen[0], "title: none | text: t0");
    assert_eq!(seen[17], "title: none | text: t17");
    for vector in &vectors {
        assert_eq!(vector.len(), 768);
        assert!(is_unit_length(vector));
    }
}

#[tokio::test]
async fn query_prefix_and_jina_passthrough() {
    let gemma = Arc::new(LoadProbe::new(0));
    let gemma_embedder = embedder_with(&gemma, LocalModel::EmbeddingGemma300M);
    gemma_embedder
        .embed(&["find rust".into()], EmbedMode::Query)
        .await
        .expect("gemma query embed");
    let gemma_seen = gemma
        .model
        .seen
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    assert_eq!(
        gemma_seen.as_slice(),
        ["task: search result | query: find rust"]
    );

    let jina = Arc::new(LoadProbe::new(0));
    let jina_embedder = embedder_with(&jina, LocalModel::JinaCodeV2Base);
    jina_embedder
        .embed(&["find rust".into()], EmbedMode::Query)
        .await
        .expect("jina query embed");
    let jina_seen = jina
        .model
        .seen
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    assert_eq!(jina_seen.as_slice(), ["find rust"]);
}

#[tokio::test]
async fn empty_input_skips_load() {
    let probe = Arc::new(LoadProbe::new(0));
    let embedder = embedder_with(&probe, LocalModel::EmbeddingGemma300M);
    let vectors = embedder.embed(&[], EmbedMode::Document).await;
    assert_eq!(vectors.ok(), Some(Vec::new()));
    assert_eq!(probe.loads.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn failed_load_retries_on_next_embed() {
    let probe = Arc::new(LoadProbe::new(1));
    let embedder = embedder_with(&probe, LocalModel::EmbeddingGemma300M);
    let first = embedder.embed(&["once".into()], EmbedMode::Document).await;
    assert!(first.is_err());
    assert_failed(&embedder).await;
    let second = embedder.embed(&["twice".into()], EmbedMode::Document).await;
    assert!(second.is_ok());
    assert_ready_loads(&embedder, &probe, 2).await;
}

#[tokio::test]
async fn embed_error_sets_failed_then_retry() {
    let probe = Arc::new(LoadProbe::new(0));
    let embedder = embedder_with(&probe, LocalModel::EmbeddingGemma300M);
    *probe
        .model
        .fail
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
    let first = embedder.embed(&["x".into()], EmbedMode::Document).await;
    assert!(first.is_err());
    assert_failed(&embedder).await;
    *probe
        .model
        .fail
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = false;
    let second = embedder.embed(&["x".into()], EmbedMode::Document).await;
    assert!(second.is_ok());
    assert_eq!(embedder.status().await, EmbedderStatus::Ready);
}

#[test]
fn model_ids_and_dims() {
    let gemma = LocalModel::EmbeddingGemma300M.embed_model();
    assert_eq!(gemma.id, "embeddinggemma-300m");
    assert_eq!(gemma.dim, 768);
    let jina = LocalModel::JinaCodeV2Base.embed_model();
    assert_eq!(jina.id, "jina-embeddings-v2-base-code");
    assert_eq!(jina.dim, 768);
}

async fn assert_reloaded_ready(embedder: &LocalEmbedder, probe: &LoadProbe) {
    embedder.prepare().await.expect("retry");
    assert_ready_loads(embedder, probe, 2).await;
}

async fn assert_ready_loads(embedder: &LocalEmbedder, probe: &LoadProbe, loads: usize) {
    assert_eq!(embedder.status().await, EmbedderStatus::Ready);
    assert_eq!(probe.loads.load(Ordering::SeqCst), loads);
}

async fn assert_failed(embedder: &LocalEmbedder) {
    assert!(matches!(
        embedder.status().await,
        EmbedderStatus::Failed { .. }
    ));
}

fn is_unit_length(vector: &[f32]) -> bool {
    let squared: f32 = vector.iter().copied().map(|value| value * value).sum();
    (squared.sqrt() - 1.0).abs() < 1e-5
}
