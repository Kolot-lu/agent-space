//! Keyword and vector search over memory chunks.

use crate::AppResult;
use crate::ports::EmbedModel;
use kas_domain::{Chunk, ProjectId, SearchKind};

/// Full-text and vector index of memory chunks.
#[async_trait::async_trait]
pub trait SearchIndex: Send + Sync {
    /// Upserts chunks by key within `project`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn upsert_chunks(&self, project: ProjectId, chunks: &[Chunk]) -> AppResult<()>;

    /// Removes chunks (and their vectors) by key.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn remove_chunks(&self, project: ProjectId, keys: &[String]) -> AppResult<()>;

    /// Keyword search returning chunk keys in relevance order.
    ///
    /// Empty `kinds` means every kind.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn keyword(
        &self,
        project: ProjectId,
        query: &str,
        kinds: &[SearchKind],
        limit: usize,
    ) -> AppResult<Vec<String>>;

    /// Loads chunks for `keys`, skipping missing keys.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn chunks(&self, project: ProjectId, keys: &[String]) -> AppResult<Vec<Chunk>>;

    /// Chunks that have no vector yet for `model`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn unembedded(
        &self,
        project: ProjectId,
        model: &EmbedModel,
        limit: usize,
    ) -> AppResult<Vec<Chunk>>;

    /// Stores vectors for previously upserted keys.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn store_vectors(
        &self,
        project: ProjectId,
        model: &EmbedModel,
        vectors: &[(String, Vec<f32>)],
    ) -> AppResult<()>;

    /// Nearest keys to `vector`, closest first. Empty `kinds` means every kind.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn nearest(
        &self,
        project: ProjectId,
        model: &EmbedModel,
        vector: &[f32],
        kinds: &[SearchKind],
        limit: usize,
    ) -> AppResult<Vec<String>>;

    /// `(embedded, total)` chunk counts for `model` in `project`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn coverage(&self, project: ProjectId, model: &EmbedModel) -> AppResult<(u64, u64)>;

    /// Chunk keys in `project` that start with `prefix`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn chunk_keys(&self, project: ProjectId, prefix: &str) -> AppResult<Vec<String>>;
}
