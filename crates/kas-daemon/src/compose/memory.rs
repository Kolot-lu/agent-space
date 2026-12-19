//! Memory and context services wired at the composition root.

use kas_app::ports::{EmbedMode, EmbedModel, Embedder, EmbedderStatus, Summarizer, SummaryRequest};
use kas_app::services::{ContextService, MemoryDeps, MemoryService};
use kas_app::{AppError, AppResult, Deps};
use kas_index::TreeSitterIndexer;
use kas_runtime::GitRepoFiles;
use kas_store::Store;
use std::sync::Arc;

/// Process-wide memory services, shared with `/mcp` in a later step.
pub(crate) struct MemoryStack {
    /// Project memory use cases.
    pub memory: Arc<MemoryService>,
    /// Task context-pack assembly.
    pub context: Arc<ContextService>,
}

/// Builds memory services over the SQLite store, tree-sitter indexer and git file reads.
///
/// Semantic search stays off: the embedder reports [`EmbedderStatus::Disabled`].
///
/// # Errors
/// Returns an error when the tree-sitter grammars fail to load.
pub(crate) fn build_memory(deps: &Deps, store: &Store) -> anyhow::Result<MemoryStack> {
    let memory = Arc::new(MemoryService::new(
        deps.clone(),
        MemoryDeps {
            records: Arc::new(store.memory()),
            code_map: Arc::new(store.code_map()),
            summaries: Arc::new(store.summaries()),
            search: Arc::new(store.search_index()),
            embedder: Arc::new(DisabledEmbedder),
            indexer: Arc::new(
                TreeSitterIndexer::new().map_err(|err| anyhow::anyhow!("code indexer: {err}"))?,
            ),
            files: Arc::new(GitRepoFiles::new()),
            summarizer: Arc::new(UnavailableSummarizer),
        },
    ));
    let context = Arc::new(ContextService::new(deps.clone(), Arc::clone(&memory)));
    Ok(MemoryStack { memory, context })
}

/// Embedder used while semantic search is switched off.
struct DisabledEmbedder;

#[async_trait::async_trait]
impl Embedder for DisabledEmbedder {
    fn model(&self) -> EmbedModel {
        EmbedModel {
            id: "embeddinggemma-300m".to_owned(),
            dim: 768,
        }
    }

    async fn status(&self) -> EmbedderStatus {
        EmbedderStatus::Disabled
    }

    async fn embed(&self, _texts: &[String], _mode: EmbedMode) -> AppResult<Vec<Vec<f32>>> {
        Err(AppError::Provider("semantic search is off".into()))
    }
}

/// Summarizer used until module summaries are wired.
struct UnavailableSummarizer;

#[async_trait::async_trait]
impl Summarizer for UnavailableSummarizer {
    async fn summarize(&self, _request: SummaryRequest) -> AppResult<String> {
        Err(AppError::Provider(
            "module summaries are not available yet".into(),
        ))
    }
}
