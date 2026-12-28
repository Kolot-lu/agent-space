//! Embedding model port.

use crate::AppResult;

/// Identifier and dimension of an embedding model.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EmbedModel {
    /// Model id, for example `embeddinggemma-300m-q4`.
    pub id: String,
    /// Vector dimension.
    pub dim: u32,
}

/// Whether texts are queries or documents (adapters add model prefixes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EmbedMode {
    /// Query-side embedding.
    Query,
    /// Document-side embedding.
    Document,
}

/// Lifecycle of a local or remote embedder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmbedderStatus {
    /// Embeddings are turned off.
    Disabled,
    /// This computer has no embedder to turn on.
    Unavailable,
    /// Model files are not on disk yet.
    NotDownloaded,
    /// Model download in progress.
    Downloading {
        /// Bytes downloaded so far.
        done: u64,
        /// Total bytes when known.
        total: Option<u64>,
    },
    /// Ready to embed.
    Ready,
    /// Embedder failed.
    Failed {
        /// Failure reason.
        reason: String,
    },
}

/// Turns texts into L2-normalised vectors.
#[async_trait::async_trait]
pub trait Embedder: Send + Sync {
    /// Model this embedder produces vectors for.
    fn model(&self) -> EmbedModel;

    /// Current download / readiness status.
    async fn status(&self) -> EmbedderStatus;

    /// Embeds `texts`; one vector per text, length [`EmbedModel::dim`], L2-normalised.
    ///
    /// # Errors
    /// Returns model failures as [`crate::AppError::Provider`].
    async fn embed(&self, texts: &[String], mode: EmbedMode) -> AppResult<Vec<Vec<f32>>>;
}
