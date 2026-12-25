//! Download progress counts only the selected model's cache folder.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::tests::LoadProbe;
use super::{LocalEmbedder, LocalEmbedderConfig, LocalModel, download_done};
use crate::model::TextModel;
use kas_app::ports::EmbedderStatus;
use std::sync::Arc;
use std::time::Duration;

#[test]
fn cache_folders_match_hf_hub_model_dirs() {
    assert_eq!(
        LocalModel::EmbeddingGemma300M.cache_folder(),
        "models--onnx-community--embeddinggemma-300m-ONNX"
    );
    assert_eq!(
        LocalModel::JinaCodeV2Base.cache_folder(),
        "models--jinaai--jina-embeddings-v2-base-code"
    );
}

#[tokio::test]
async fn download_progress_ignores_another_models_cache_files() {
    let cache = tempfile::tempdir().expect("cache");
    write_sized(
        &cache
            .path()
            .join(LocalModel::EmbeddingGemma300M.cache_folder())
            .join("blobs")
            .join("gemma"),
        40,
    );
    write_sized(
        &cache
            .path()
            .join(LocalModel::JinaCodeV2Base.cache_folder())
            .join("blobs")
            .join("jina"),
        80,
    );
    let mut probe = LoadProbe::new(0);
    probe.delay_ms = 80;
    let probe = Arc::new(probe);
    let embedder = Arc::new(embedder_in_cache(&probe, cache.path().to_path_buf()));
    let handle = Arc::clone(&embedder);
    let running = tokio::spawn(async move { handle.prepare().await });
    let status = wait_downloading(embedder.as_ref()).await;
    match status {
        EmbedderStatus::Downloading { done, total } => {
            assert_eq!(done, 40);
            assert_eq!(total, Some(LocalModel::EmbeddingGemma300M.download_bytes()));
            assert!(done <= total.unwrap_or(0));
        }
        other => panic!("expected downloading, got {other:?}"),
    }
    running.await.expect("load task").expect("prepare");
}

#[test]
fn download_progress_clamps_done_to_the_model_size() {
    let total = LocalModel::EmbeddingGemma300M.download_bytes();
    assert_eq!(download_done(total.saturating_add(50), total), total);
    assert_eq!(download_done(40, total), 40);
}

fn embedder_in_cache(probe: &Arc<LoadProbe>, cache_dir: std::path::PathBuf) -> LocalEmbedder {
    let loader_probe = Arc::clone(probe);
    LocalEmbedder::with_loader(
        LocalEmbedderConfig {
            cache_dir,
            model: LocalModel::EmbeddingGemma300M,
            threads: 4,
        },
        Arc::new(move |_threads| {
            loader_probe
                .loads
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if loader_probe.delay_ms > 0 {
                std::thread::sleep(Duration::from_millis(loader_probe.delay_ms));
            }
            Ok(Arc::clone(&loader_probe.model) as Arc<dyn TextModel>)
        }),
    )
}

async fn wait_downloading(embedder: &LocalEmbedder) -> EmbedderStatus {
    tokio::time::timeout(Duration::from_secs(1), async {
        loop {
            let status = kas_app::ports::Embedder::status(embedder).await;
            if matches!(status, EmbedderStatus::Downloading { .. }) {
                return status;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("download started")
}

fn write_sized(path: &std::path::Path, bytes: u64) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("cache folder");
    }
    let len = usize::try_from(bytes).expect("test file size");
    std::fs::write(path, vec![0_u8; len]).expect("cache file");
}

#[cfg(unix)]
#[tokio::test]
async fn old_full_precision_files_are_ignored_then_removed_after_load() {
    let cache = tempfile::tempdir().expect("cache");
    let folder = cache
        .path()
        .join(LocalModel::EmbeddingGemma300M.cache_folder());
    let onnx = folder.join("snapshots").join("rev").join("onnx");
    std::fs::create_dir_all(&onnx).expect("snapshot");
    write_sized(&folder.join("blobs").join("old"), 500);
    write_sized(&folder.join("blobs").join("new"), 40);
    std::os::unix::fs::symlink(
        folder.join("blobs").join("old"),
        onnx.join("model.onnx_data"),
    )
    .expect("old link");
    std::os::unix::fs::symlink(folder.join("blobs").join("new"), onnx.join("model_q4.onnx"))
        .expect("new link");
    let mut probe = LoadProbe::new(0);
    probe.delay_ms = 80;
    let probe = Arc::new(probe);
    let embedder = Arc::new(embedder_in_cache(&probe, cache.path().to_path_buf()));
    let handle = Arc::clone(&embedder);
    let running = tokio::spawn(async move { handle.prepare().await });
    match wait_downloading(embedder.as_ref()).await {
        EmbedderStatus::Downloading { done, .. } => assert_eq!(done, 40),
        other => panic!("expected downloading, got {other:?}"),
    }
    running.await.expect("load task").expect("prepare");
    assert!(!folder.join("blobs").join("old").exists());
    assert!(!onnx.join("model.onnx_data").exists());
    assert!(folder.join("blobs").join("new").exists());
    assert!(onnx.join("model_q4.onnx").exists());
}
