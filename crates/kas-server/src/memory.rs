//! Semantic-search switch injected by the composition root.

use futures_util::future::BoxFuture;
use kas_app::AppResult;
use kas_app::ports::EmbedderStatus;
use std::sync::Arc;

/// Persists the user flag, flips the embedder switch, and returns the new embedder status.
pub type SetSemanticSearch =
    Arc<dyn Fn(bool) -> BoxFuture<'static, AppResult<(bool, EmbedderStatus)>> + Send + Sync>;
