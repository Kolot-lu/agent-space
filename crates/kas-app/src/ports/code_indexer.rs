//! Synchronous code indexer (CPU-bound; callers use `spawn_blocking`).

use crate::AppResult;
use kas_domain::{BlobHash, FileIndex, Language};

/// Parses source files into a [`FileIndex`] and ranks symbols.
pub trait CodeIndexer: Send + Sync {
    /// Language for `path`, or `None` when unsupported.
    fn language_of(&self, path: &str) -> Option<Language>;

    /// Indexes one file. `Ok(None)` means unsupported language; parse errors yield a partial index.
    ///
    /// # Errors
    /// Returns indexer failures as [`crate::AppError::Runtime`].
    fn index_file(&self, path: &str, source: &str, blob: BlobHash) -> AppResult<Option<FileIndex>>;

    /// PageRank-style scores as `(path, qualified, rank)`; ranks sum to about 1.0.
    fn rank(&self, files: &[FileIndex]) -> Vec<(String, String, f64)>;
}
