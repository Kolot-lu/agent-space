//! Local `fastembed` embedder with lazy model download.

use crate::error::{EmbedError, into_app_result, local_error};
use crate::lock::lock;
use crate::model::{TextModel, load_fastembed};
use crate::prefix::apply_prefix;
use crate::vector::{empty_output, normalise_batch};
use kas_app::AppResult;
use kas_app::ports::{EmbedMode, EmbedModel, Embedder, EmbedderStatus};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::OnceCell;

const LOCAL_BATCH: usize = 16;
const DEFAULT_THREADS: usize = 4;

/// Local embedding model available without an API key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LocalModel {
    /// Default multilingual model (`embeddinggemma-300m`, 768 dims).
    #[default]
    EmbeddingGemma300M,
    /// Smaller code-oriented alternative (`jina-embeddings-v2-base-code`, 768 dims).
    JinaCodeV2Base,
}

impl LocalModel {
    /// Port identifier and dimension for this model.
    #[must_use]
    pub fn embed_model(self) -> EmbedModel {
        match self {
            Self::EmbeddingGemma300M => EmbedModel {
                id: "embeddinggemma-300m".into(),
                dim: 768,
            },
            Self::JinaCodeV2Base => EmbedModel {
                id: "jina-embeddings-v2-base-code".into(),
                dim: 768,
            },
        }
    }
}

/// Settings for [`LocalEmbedder`].
#[derive(Debug, Clone)]
pub struct LocalEmbedderConfig {
    /// Directory that stores downloaded model files.
    pub cache_dir: PathBuf,
    /// Which local model to load.
    pub model: LocalModel,
    /// ONNX intra-op thread count (0 uses 4).
    pub threads: usize,
}

type ModelLoader = Arc<dyn Fn() -> Result<Arc<dyn TextModel>, EmbedError> + Send + Sync>;

/// Offline embedder backed by a local ONNX model.
pub struct LocalEmbedder {
    config: LocalEmbedderConfig,
    loader: ModelLoader,
    loaded: OnceCell<Arc<dyn TextModel>>,
    status: Mutex<EmbedderStatus>,
}

impl LocalEmbedder {
    /// Creates a lazy embedder. Nothing is downloaded or loaded until the first [`Embedder::embed`].
    #[must_use]
    pub fn new(config: LocalEmbedderConfig) -> Self {
        let cache_dir = config.cache_dir.clone();
        let model = config.model;
        let threads = normalised_threads(config.threads);
        let loader = Arc::new(move || load_fastembed(&cache_dir, model, threads));
        Self::with_loader(config, loader)
    }

    /// Test constructor that injects a [`TextModel`] loader.
    #[must_use]
    pub(crate) fn with_loader(mut config: LocalEmbedderConfig, loader: ModelLoader) -> Self {
        config.threads = normalised_threads(config.threads);
        Self {
            config,
            loader,
            loaded: OnceCell::new(),
            status: Mutex::new(EmbedderStatus::NotDownloaded),
        }
    }

    fn set_status(&self, status: EmbedderStatus) {
        *lock(&self.status) = status;
    }

    fn current_status(&self) -> EmbedderStatus {
        lock(&self.status).clone()
    }

    async fn ensure_loaded(&self) -> Result<Arc<dyn TextModel>, EmbedError> {
        if let Some(model) = self.loaded.get() {
            return Ok(Arc::clone(model));
        }
        self.set_status(EmbedderStatus::Downloading {
            done: 0,
            total: None,
        });
        let loader = Arc::clone(&self.loader);
        let result = self
            .loaded
            .get_or_try_init(|| async move {
                tokio::task::spawn_blocking(move || loader())
                    .await
                    .map_err(|_| local_error("local embedding model load was cancelled"))?
            })
            .await;
        match result {
            Ok(model) => {
                self.set_status(EmbedderStatus::Ready);
                Ok(Arc::clone(model))
            }
            Err(error) => {
                self.set_status(EmbedderStatus::Failed {
                    reason: error.to_string(),
                });
                Err(error)
            }
        }
    }

    async fn embed_loaded(
        &self,
        texts: &[String],
        mode: EmbedMode,
    ) -> Result<Vec<Vec<f32>>, EmbedError> {
        let model = self.ensure_loaded().await?;
        let prepared: Vec<String> = texts
            .iter()
            .map(|text| apply_prefix(self.config.model, mode, text))
            .collect();
        let dim = self.config.model.embed_model().dim;
        let mut output = Vec::with_capacity(prepared.len());
        for batch in prepared.chunks(LOCAL_BATCH) {
            let model = Arc::clone(&model);
            let batch = batch.to_vec();
            match tokio::task::spawn_blocking(move || model.embed(batch)).await {
                Ok(Ok(vectors)) => output.extend(vectors),
                Ok(Err(error)) => return Err(self.fail(error)),
                Err(_) => {
                    return Err(self.fail(local_error("local embedding inference was cancelled")));
                }
            }
        }
        match normalise_batch(output, texts.len(), dim) {
            Ok(vectors) => {
                self.set_status(EmbedderStatus::Ready);
                Ok(vectors)
            }
            Err(error) => Err(self.fail(error)),
        }
    }

    fn fail(&self, error: EmbedError) -> EmbedError {
        self.set_status(EmbedderStatus::Failed {
            reason: error.to_string(),
        });
        error
    }
}

#[async_trait::async_trait]
impl Embedder for LocalEmbedder {
    fn model(&self) -> EmbedModel {
        self.config.model.embed_model()
    }

    async fn status(&self) -> EmbedderStatus {
        match self.current_status() {
            status @ (EmbedderStatus::Ready
            | EmbedderStatus::Downloading { .. }
            | EmbedderStatus::Failed { .. }) => status,
            EmbedderStatus::Disabled | EmbedderStatus::NotDownloaded => {
                EmbedderStatus::NotDownloaded
            }
        }
    }

    async fn embed(&self, texts: &[String], mode: EmbedMode) -> AppResult<Vec<Vec<f32>>> {
        if let Some(empty) = empty_output(texts) {
            return Ok(empty);
        }
        into_app_result(self.embed_loaded(texts, mode).await)
    }
}

fn normalised_threads(threads: usize) -> usize {
    if threads == 0 {
        DEFAULT_THREADS
    } else {
        threads
    }
}

#[cfg(test)]
mod tests;
