//! Crate-private text-model backend used by [`crate::LocalEmbedder`].

use crate::error::EmbedError;

#[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
pub(crate) use onnx::load_fastembed;

/// Synchronous text embedding backend.
pub(crate) trait TextModel: Send + Sync {
    /// Embeds `texts` in input order.
    ///
    /// # Errors
    /// Returns when inference fails.
    fn embed(&self, texts: Vec<String>) -> Result<Vec<Vec<f32>>, EmbedError>;
}

#[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
mod onnx {
    use super::TextModel;
    use crate::error::{EmbedError, local_error, public_cache_error};
    use crate::local::LocalModel;
    use crate::lock::lock;
    use fastembed::{AutoDevicePolicy, EmbeddingModel, TextEmbedding, TextInitOptions};
    use std::path::Path;
    use std::sync::Mutex;

    /// Token cap per text. Symbol chunks keep their signature, doc and the start of the body;
    /// attention cost grows with the square of this length.
    const MAX_TOKENS: usize = 256;

    /// ONNX `fastembed` session pinned to the CPU.
    pub(crate) struct FastembedModel {
        inner: Mutex<TextEmbedding>,
    }

    impl FastembedModel {
        /// Downloads (if needed) and loads `model` into `cache_dir`.
        ///
        /// # Errors
        /// Returns when the download or ONNX session cannot start.
        pub(crate) fn load(
            cache_dir: &Path,
            model: LocalModel,
            threads: usize,
        ) -> Result<Self, EmbedError> {
            let threads = threads.max(1);
            let options = TextInitOptions::new(embedding_model(model))
                .with_cache_dir(cache_dir.to_path_buf())
                .with_show_download_progress(false)
                .with_intra_threads(threads)
                .with_auto_device(AutoDevicePolicy::PreferCPU)
                .with_max_length(MAX_TOKENS);
            tracing::info!(
                model = model.embed_model().id.as_str(),
                threads,
                "loading local embedding model"
            );
            let session = TextEmbedding::try_new(options)
                .map_err(|error| local_error(public_cache_error(cache_dir, &error.to_string())))?;
            Ok(Self {
                inner: Mutex::new(session),
            })
        }
    }

    impl TextModel for FastembedModel {
        fn embed(&self, texts: Vec<String>) -> Result<Vec<Vec<f32>>, EmbedError> {
            let mut session = lock(&self.inner);
            session
                .embed(&texts, Some(texts.len().max(1)))
                .map_err(|error| local_error(format!("local embedding inference failed: {error}")))
        }
    }

    fn embedding_model(model: LocalModel) -> EmbeddingModel {
        match model {
            LocalModel::EmbeddingGemma300M => EmbeddingModel::EmbeddingGemma300MQ4,
            LocalModel::JinaCodeV2Base => EmbeddingModel::JinaEmbeddingsV2BaseCode,
        }
    }

    /// Loader used by the production local embedder.
    pub(crate) fn load_fastembed(
        cache_dir: &Path,
        model: LocalModel,
        threads: usize,
    ) -> Result<std::sync::Arc<dyn TextModel>, EmbedError> {
        Ok(std::sync::Arc::new(FastembedModel::load(
            cache_dir, model, threads,
        )?))
    }
}

/// Never called: [`crate::LocalEmbedder`] refuses before loading where there is no model.
#[cfg(not(not(all(target_os = "macos", target_arch = "x86_64"))))]
pub(crate) fn load_fastembed(
    _cache_dir: &std::path::Path,
    _model: crate::local::LocalModel,
    _threads: usize,
) -> Result<std::sync::Arc<dyn TextModel>, EmbedError> {
    Err(crate::error::local_error(crate::local::NO_LOCAL_MODEL))
}
