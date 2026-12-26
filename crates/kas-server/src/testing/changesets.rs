//! In-memory changeset and onboarding services for UI harnesses.

use kas_app::ports::{ChangesetRepo, FeedRepo, OnboardingRepo, RepoDetector, RepoFiles};
use kas_app::testing::{
    FakeChangesetRepo, FakeOnboardingRepo, FakeRepoDetector, FakeRepoFiles, InMemoryFeedRepo,
};
use kas_app::{
    AgentService, AutonomyService, ChangesetService, ChangesetTargets, Deps, MailboxNotifier,
    MailboxService, MessageDeliverer, OnboardingService, RulesService, SecretsService,
    SettingsService, ToolingService, services::MemoryService,
};
use std::sync::Arc;

/// Shared changeset graph plus the detector tests plant findings on.
pub struct TestChangesets {
    /// Settings changesets shared with the server.
    pub changesets: Arc<ChangesetService>,
    /// Onboarding service shared with the server.
    pub onboarding: Arc<OnboardingService>,
    /// Scripted detector behind [`Self::onboarding`].
    pub detector: Arc<FakeRepoDetector>,
}

/// Owning services needed to build the changeset graph.
pub struct TestChangesetDeps {
    /// Shared deps.
    pub deps: Deps,
    /// Agent lookup for settings views.
    pub agents: Arc<AgentService>,
    /// Coordinator notes after onboarding.
    pub mailbox: Arc<MailboxService>,
    /// Role/model overrides.
    pub settings: Arc<SettingsService>,
    /// Code-map indexing.
    pub memory: Arc<MemoryService>,
    /// Proposed rules.
    pub rules: Arc<RulesService>,
    /// Secret import.
    pub secrets: Arc<SecretsService>,
    /// Autonomy policy.
    pub autonomy: Arc<AutonomyService>,
    /// Repo files for rule import preview.
    pub files: Arc<FakeRepoFiles>,
    /// Project MCP servers.
    pub tooling: Arc<ToolingService>,
}

/// Builds changeset and onboarding services over the same owning services as `/ui`.
#[must_use]
pub fn test_changeset_services(parts: TestChangesetDeps) -> TestChangesets {
    let feed = Arc::new(InMemoryFeedRepo::new()) as Arc<dyn FeedRepo>;
    let changesets = ChangesetService::new(
        parts.deps.clone(),
        Arc::new(FakeChangesetRepo::new()) as Arc<dyn ChangesetRepo>,
        feed,
        ChangesetTargets {
            settings: parts.settings,
            rules: parts.rules,
            memory: parts.memory,
            secrets: parts.secrets,
            autonomy: parts.autonomy,
            agents: parts.agents,
            tooling: parts.tooling,
            plan: kas_app::PlanSlot::default(),
        },
    );
    let detector = Arc::new(FakeRepoDetector::new());
    let notes: Arc<dyn MessageDeliverer> =
        MailboxNotifier::new(parts.mailbox, Arc::clone(&parts.deps.agents));
    let findings_repo = Arc::new(FakeOnboardingRepo::new()) as Arc<dyn OnboardingRepo>;
    let detector_port = Arc::clone(&detector) as Arc<dyn RepoDetector>;
    let files_port = parts.files as Arc<dyn RepoFiles>;
    let onboarding = OnboardingService::new(
        parts.deps,
        Arc::clone(&changesets),
        detector_port,
        findings_repo,
        files_port,
        notes,
    );
    TestChangesets {
        changesets,
        onboarding,
        detector,
    }
}
