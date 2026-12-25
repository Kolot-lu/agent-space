//! Keyword and vector search over memory chunks.

use crate::AppResult;
use crate::ports::EmbedModel;
use kas_domain::{Chunk, ProjectId, SearchKind};

/// Code symbols shorter than this, without a doc comment, get no vector.
pub const TRIVIAL_SYMBOL_MAX_CHARS: usize = 120;

/// Whether `chunk` is worth an embedding.
///
/// Undocumented one-line code symbols (short consts, fields, one-line functions) stay in
/// keyword search and the code map but never get a vector; `unembedded` skips them and
/// `coverage` leaves them out. A symbol chunk's text is `signature`, optional doc, then
/// body joined by newlines, so fewer than two newlines means "no doc".
#[must_use]
pub fn wants_vector(chunk: &Chunk) -> bool {
    if chunk.kind != SearchKind::Symbol {
        return true;
    }
    let newlines = chunk.text.matches('\n').count();
    newlines >= 2 || chunk.text.chars().count() >= TRIVIAL_SYMBOL_MAX_CHARS
}

/// Full-text and vector index of memory chunks.
#[async_trait::async_trait]
pub trait SearchIndex: Send + Sync {
    /// Upserts chunks by key within `project`.
    ///
    /// A chunk whose title or text changed loses its vectors; an unchanged one keeps them.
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

    /// Chunks that have no vector yet for `model`, skipping chunks [`wants_vector`] rejects.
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

    /// `(embedded, total)` counts for `model` in `project`, over chunks [`wants_vector`] accepts.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn coverage(&self, project: ProjectId, model: &EmbedModel) -> AppResult<(u64, u64)>;

    /// Renames chunks `from` → `to`, keeping their vectors. A pair is skipped when `from` is
    /// missing or `to` already exists. Returns how many chunks moved.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn rekey_chunks(&self, project: ProjectId, pairs: &[(String, String)]) -> AppResult<u64>;

    /// Chunk keys in `project` that start with `prefix`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn chunk_keys(&self, project: ProjectId, prefix: &str) -> AppResult<Vec<String>>;
}
