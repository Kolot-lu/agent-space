//! Fake semantic-search callbacks for the UI test harness.

use super::harness_flags::{persist_flag, read_flag};
use crate::{GetSemanticSearch, SetSemanticSearch};
use kas_app::ports::EmbedderStatus;
use kas_app::{AppEvent, EventBus, SemanticModelInfo, SemanticSearchStatus};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) fn test_semantic_switch(
    embedder: Arc<kas_app::testing::FakeEmbedder>,
    settings_path: PathBuf,
    models_dir: PathBuf,
    bus: Arc<dyn EventBus>,
) -> SetSemanticSearch {
    Arc::new(move |on| {
        let embedder = Arc::clone(&embedder);
        let settings_path = settings_path.clone();
        let models_dir = models_dir.clone();
        let bus = Arc::clone(&bus);
        Box::pin(async move {
            persist_flag(&settings_path, on)?;
            if on {
                if matches!(
                    kas_app::ports::Embedder::status(embedder.as_ref()).await,
                    EmbedderStatus::Failed { .. }
                ) {
                    embedder.set_status(EmbedderStatus::NotDownloaded);
                }
                embedder.set_status(EmbedderStatus::Ready);
            } else {
                embedder.set_status(EmbedderStatus::Disabled);
            }
            let status = snapshot(&embedder, on, &models_dir).await;
            bus.publish(AppEvent::SemanticSearchChanged {
                status: status.clone(),
            });
            Ok(status)
        })
    })
}

pub(super) fn test_semantic_status(
    embedder: Arc<kas_app::testing::FakeEmbedder>,
    settings_path: PathBuf,
    models_dir: PathBuf,
) -> GetSemanticSearch {
    Arc::new(move || {
        let embedder = Arc::clone(&embedder);
        let settings_path = settings_path.clone();
        let models_dir = models_dir.clone();
        Box::pin(async move {
            let enabled = read_flag(&settings_path);
            Ok(snapshot(&embedder, enabled, &models_dir).await)
        })
    })
}

async fn snapshot(
    embedder: &kas_app::testing::FakeEmbedder,
    enabled: bool,
    models_dir: &Path,
) -> SemanticSearchStatus {
    SemanticSearchStatus {
        enabled,
        embedder: kas_app::ports::Embedder::status(embedder).await,
        model: SemanticModelInfo {
            name: "EmbeddingGemma 300M (q4)".into(),
            download_bytes: 218_727_651,
            location: models_dir.to_string_lossy().into_owned(),
            disk_free_bytes: 1,
        },
    }
}
