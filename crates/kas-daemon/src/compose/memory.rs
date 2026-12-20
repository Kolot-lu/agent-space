//! Memory and context services wired at the composition root.

use crate::memory_settings::{load_semantic_search, local_embedder_config};
use crate::plan_index_jobs::spawn_plan_index_jobs;
use kas_app::services::{AgentSummarizer, ContextService, MemoryDeps, MemoryService};
use kas_app::{Deps, SettingsService};
use kas_embed::{LocalEmbedder, SwitchableEmbedder};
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
    settings: Arc<SettingsService>,
) -> anyhow::Result<MemoryStack> {
    let enabled = load_semantic_search(data_dir);
    let local = Arc::new(LocalEmbedder::new(local_embedder_config(data_dir)));
    let embedder = Arc::new(SwitchableEmbedder::from_local(local, enabled));
    let plans = Arc::new(store.plans());
    let memory = Arc::new(
        MemoryService::new(
            deps.clone(),
            MemoryDeps {
                records: Arc::new(store.memory()),
                code_map: Arc::new(store.code_map()),
                summaries: Arc::new(store.summaries()),
                search: Arc::new(store.search_index()),
                embedder: Arc::clone(&embedder) as Arc<dyn kas_app::ports::Embedder>,
                indexer: Arc::new(
                    TreeSitterIndexer::new()
                        .map_err(|err| anyhow::anyhow!("code indexer: {err}"))?,
                ),
                files: Arc::new(GitRepoFiles::new()),
                summarizer: Arc::new(AgentSummarizer::new(
                    deps.clone(),
                    settings,
                    Arc::clone(&deps.connector),
                )),
            },
        )
        .with_plans(Arc::clone(&plans) as Arc<dyn kas_app::ports::PlanRepo>),
    );
    spawn_plan_index_jobs(Arc::clone(&memory), deps.clone());
    let context = Arc::new(
        ContextService::new(deps.clone(), Arc::clone(&memory))
            .with_plans(plans as Arc<dyn kas_app::ports::PlanRepo>),
    );
    Ok(MemoryStack {
        memory,
        context,
        embedder,
    })
}
