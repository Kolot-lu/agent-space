//! Memory and context services wired at the composition root.

use crate::memory_settings::load_semantic_search;
use kas_app::ports::{Summarizer, SummaryRequest};
use kas_app::services::{ContextService, MemoryDeps, MemoryService};
use kas_app::{AppError, AppResult, Deps};
use kas_embed::{LocalEmbedder, LocalEmbedderConfig, LocalModel, SwitchableEmbedder};
use kas_index::TreeSitterIndexer;
use kas_runtime::GitRepoFiles;
use kas_store::Store;
use std::path::Path;
use std::sync::Arc;

/// Process-wide memory services, shared with `/mcp` in a later step.
pub(crate) struct MemoryStack {
    /// Project memory use cases.
    pub memory: Arc<MemoryService>,
    /// Task context-pack assembly.
    pub context: Arc<ContextService>,
    /// User-controlled semantic-search switch over the local embedder.
    pub embedder: Arc<SwitchableEmbedder>,
}

/// Builds memory services over the SQLite store, tree-sitter indexer and git file reads.
///
/// Semantic search stays off until the saved flag is on. The local model is not downloaded
/// until the first embed after the switch is on.
///
/// # Errors
/// Returns an error when the tree-sitter grammars fail to load.
pub(crate) fn build_memory(
    deps: &Deps,
    store: &Store,
    data_dir: &Path,
) -> anyhow::Result<MemoryStack> {
    let enabled = load_semantic_search(data_dir);
    let local = LocalEmbedder::new(LocalEmbedderConfig {
        cache_dir: data_dir.join("models"),
        model: LocalModel::default(),
        threads: 0,
    });
    let embedder = Arc::new(SwitchableEmbedder::new(
        Arc::new(local) as Arc<dyn kas_app::ports::Embedder>,
        enabled,
    ));
    let memory = Arc::new(MemoryService::new(
        deps.clone(),
        MemoryDeps {
            records: Arc::new(store.memory()),
            code_map: Arc::new(store.code_map()),
            summaries: Arc::new(store.summaries()),
            search: Arc::new(store.search_index()),
            embedder: Arc::clone(&embedder) as Arc<dyn kas_app::ports::Embedder>,
            indexer: Arc::new(
                TreeSitterIndexer::new().map_err(|err| anyhow::anyhow!("code indexer: {err}"))?,
            ),
            files: Arc::new(GitRepoFiles::new()),
            summarizer: Arc::new(UnavailableSummarizer),
        },
    ));
    let context = Arc::new(ContextService::new(deps.clone(), Arc::clone(&memory)));
    Ok(MemoryStack {
        memory,
        context,
        embedder,
    })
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
