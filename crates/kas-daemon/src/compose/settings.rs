//! One `ChangesetService` and one `OnboardingService` for `/mcp` and later `/ui`.

use super::memory::MemoryStack;
use super::runtime::RuntimeGraph;
use kas_app::ports::ToolingRepo;
use kas_app::ports::{ChangesetRepo, OnboardingRepo, RepoDetector, RepoFiles, SkillFiles};
use kas_app::{
    ChangesetService, ChangesetTargets, Deps, ForgeService, MailboxNotifier, MessageDeliverer,
    OnboardingService, QuestionService, SecretsService, SettingsService, ToolingService,
};
use kas_index::IndexRepoDetector;
use kas_runtime::{FsSkillFiles, GitRepoFiles};
use kas_store::Store;
use std::path::PathBuf;
use std::sync::Arc;

/// Services built after recovery: secrets, coordinator questions and the two settings
/// services, each built once for `/mcp` and later `/ui`.
pub(super) struct SettingsWire {
    pub secrets: Arc<SecretsService>,
    pub questions: Arc<QuestionService>,
    pub changesets: Arc<ChangesetService>,
    pub onboarding: Arc<OnboardingService>,
    pub tooling: Arc<ToolingService>,
    pub forge: Arc<ForgeService>,
    pub notify: Arc<kas_app::NotifyService>,
}

/// Builds the process-wide changeset service over shared owning services.
pub(super) fn build_changesets(
    store: &Store,
    deps: Deps,
    settings: Arc<SettingsService>,
    memory_stack: &MemoryStack,
    graph: &RuntimeGraph,
    secrets: Arc<SecretsService>,
    data_dir: PathBuf,
) -> (Arc<ChangesetService>, Arc<ToolingService>) {
    let tooling = Arc::new(ToolingService::new(
        deps.clone(),
        Arc::new(store.tooling()) as Arc<dyn ToolingRepo>,
        Arc::new(GitRepoFiles::new()) as Arc<dyn RepoFiles>,
        Arc::clone(&secrets),
        Arc::new(FsSkillFiles::new()) as Arc<dyn SkillFiles>,
        data_dir,
    ));
    let feed = super::redaction::feed(store, &deps);
    let changesets = ChangesetService::new(
        deps,
        Arc::new(store.changesets()) as Arc<dyn ChangesetRepo>,
        feed,
        ChangesetTargets {
            settings,
            rules: Arc::clone(&memory_stack.rules),
            memory: Arc::clone(&memory_stack.memory),
            secrets,
            autonomy: Arc::clone(&graph.autonomy),
            agents: Arc::clone(&graph.agents),
            tooling: Arc::clone(&tooling),
            plan: kas_app::PlanSlot::default(),
        },
    );
    (changesets, tooling)
}

/// Builds the process-wide onboarding service over the shared changeset service.
pub(super) fn build_onboarding(
    store: &Store,
    deps: Deps,
    changesets: Arc<ChangesetService>,
    graph: &RuntimeGraph,
) -> Arc<OnboardingService> {
    let notes: Arc<dyn MessageDeliverer> =
        MailboxNotifier::new(Arc::clone(&graph.mailbox), Arc::clone(&deps.agents));
    OnboardingService::new(
        deps,
        changesets,
        Arc::new(IndexRepoDetector) as Arc<dyn RepoDetector>,
        Arc::new(store.onboarding()) as Arc<dyn OnboardingRepo>,
        Arc::new(GitRepoFiles::new()) as Arc<dyn RepoFiles>,
        notes,
    )
}
