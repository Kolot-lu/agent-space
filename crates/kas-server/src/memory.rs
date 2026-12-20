//! Semantic-search switch injected by the composition root.

use futures_util::future::BoxFuture;
use kas_app::{AppResult, SemanticSearchStatus};
use std::sync::Arc;

/// Persists the user flag, flips the embedder switch, and returns the new snapshot.
pub type SetSemanticSearch =
    Arc<dyn Fn(bool) -> BoxFuture<'static, AppResult<SemanticSearchStatus>> + Send + Sync>;

/// Reads the current device-wide semantic-search snapshot.
pub type GetSemanticSearch =
    Arc<dyn Fn() -> BoxFuture<'static, AppResult<SemanticSearchStatus>> + Send + Sync>;
