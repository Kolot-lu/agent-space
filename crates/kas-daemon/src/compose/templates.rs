//! Project template wiring: stored imports, git sources and the archive's secret rewriting.

use super::finish::AfterRecovery;
use super::redaction;
use super::runtime::RuntimeGraph;
use kas_app::ports::{PlaceholderScrubber, RepoCloner, TemplateRepo, ToolingRepo};
use kas_app::{ChangesetService, Deps, SecretsService, TemplateDeps, TemplateService};
use kas_runtime::GitRepoCloner;
use kas_store::{ArchiveScrubber, Store};
use std::sync::Arc;

/// Builds the process-wide template service.
pub(super) fn build(
    store: &Store,
    deps: &Deps,
    ready: &AfterRecovery,
    graph: &RuntimeGraph,
    secrets: &Arc<SecretsService>,
    changesets: &Arc<ChangesetService>,
) -> Arc<TemplateService> {
    TemplateService::new(TemplateDeps {
        deps: deps.clone(),
        repo: Arc::new(store.templates()) as Arc<dyn TemplateRepo>,
        tooling: Arc::new(store.tooling()) as Arc<dyn ToolingRepo>,
        rules: Arc::clone(&ready.memory_stack.rules),
        settings: Arc::clone(&ready.settings),
        autonomy: Arc::clone(&graph.autonomy),
        secrets: Arc::clone(secrets),
        changesets: Arc::clone(changesets),
        cloner: Arc::new(GitRepoCloner::new()) as Arc<dyn RepoCloner>,
        scrubber: Arc::new(ArchiveScrubber) as Arc<dyn PlaceholderScrubber>,
        redaction: redaction::bound(deps),
    })
}
