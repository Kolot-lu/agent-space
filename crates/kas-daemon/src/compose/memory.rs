//! Memory and context services wired at the composition root.

use crate::memory_settings::{load_semantic_search, local_embedder_config};
use crate::plan_index_jobs::spawn_plan_index_jobs;
use kas_app::ports::{ContextSnapshotRepo, QuestionRepo, ReportRepo, RuleRepo};
use kas_app::services::{
    AgentSummarizer, ContextService, MailboxService, MemoryDeps, MemoryService, RulesService,
};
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
    /// Project rules (propose, list, pack selection).
    pub rules: Arc<RulesService>,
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
    mailbox: Arc<MailboxService>,
) -> anyhow::Result<MemoryStack> {
    let enabled = load_semantic_search(data_dir);
    let local = Arc::new(LocalEmbedder::new(local_embedder_config(data_dir)));
    let embedder = Arc::new(SwitchableEmbedder::from_local(local, enabled));
    let plans = Arc::new(store.plans());
    let plan_repo = Arc::clone(&plans) as Arc<dyn kas_app::ports::PlanRepo>;
    let memory_ports = MemoryDeps {
        records: super::redaction::memory(store, deps),
        code_map: Arc::new(store.code_map()),
        summaries: Arc::new(store.summaries()),
        search: Arc::new(store.search_index()),
        embedder: Arc::clone(&embedder) as Arc<dyn kas_app::ports::Embedder>,
        indexer: Arc::new(
            TreeSitterIndexer::new().map_err(|err| anyhow::anyhow!("code indexer: {err}"))?,
        ),
        files: Arc::new(GitRepoFiles::new()),
        summarizer: Arc::new(AgentSummarizer::new(
            deps.clone(),
            settings,
            Arc::clone(&deps.connector),
        )),
    };
    let memory = Arc::new(
        MemoryService::new(deps.clone(), memory_ports.clone()).with_plans(Arc::clone(&plan_repo)),
    );
    spawn_plan_index_jobs(Arc::clone(&memory), deps.clone());
    let rules = Arc::new(build_rules(deps, memory_ports, store, &plan_repo));
    let context = Arc::new(
        ContextService::new(deps.clone(), Arc::clone(&memory))
            .with_plans(plan_repo)
            .with_rules(Arc::clone(&rules))
            .with_snapshots(Arc::new(store.context_snapshots()) as Arc<dyn ContextSnapshotRepo>)
            .with_mailbox(mailbox)
            .with_reports(Arc::new(store.reports()) as Arc<dyn ReportRepo>)
            .with_questions(Arc::new(store.questions()) as Arc<dyn QuestionRepo>),
    );
    Ok(MemoryStack {
        memory,
        context,
        rules,
        embedder,
    })
}

fn build_rules(
    deps: &Deps,
    memory_ports: MemoryDeps,
    store: &Store,
    plans: &Arc<dyn kas_app::ports::PlanRepo>,
) -> RulesService {
    RulesService::new(
        deps.clone(),
        memory_ports,
        Arc::new(store.rules()) as Arc<dyn RuleRepo>,
    )
    .with_plans(Arc::clone(plans))
}
