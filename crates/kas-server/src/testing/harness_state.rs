//! Live `/ui` test server handles.

use kas_app::testing::{
    FakeCommandRunner, FakeConnector, FakeModelDiscovery, FakePlanRepo, FakeSettingsRepo,
    InMemorySecretStore, MemoryFakes, ScriptedProviderSetup,
};
use kas_app::{
    AgentService, CommandService, ContextService, Deps, LimitService, MailboxService, RulesService,
};
use std::path::PathBuf;
use std::sync::Arc;

/// Scripted Preview ports behind [`UiHarness::preview`].
#[derive(Default)]
pub struct PreviewFakes {
    /// Listening sockets.
    pub listening: Arc<kas_app::testing::FakeListening>,
    /// Process table.
    pub procs: Arc<kas_app::testing::FakeProcesses>,
    /// Agent roots.
    pub roots: Arc<kas_app::testing::FakeAgentRoots>,
    /// Headless browser double.
    pub taker: Arc<kas_app::testing::FakeScreenshotTaker>,
    /// Screenshot links and settings.
    pub repo: Arc<kas_app::testing::InMemoryPreviewRepo>,
}

/// Live `/ui` test server handles.
pub struct UiHarness {
    /// Self-update service and its scripted ports.
    pub update: super::update::UpdateFakes,
    /// Preview service shared with the server (tests call `scan` to simulate a tick).
    pub preview: Arc<kas_app::PreviewService>,
    /// Scripted Preview ports.
    pub preview_fakes: PreviewFakes,
    /// WebSocket URL (`ws://127.0.0.1:<port>/ui`).
    pub url: String,
    /// Bound TCP address (for port-free checks after shutdown).
    pub addr: std::net::SocketAddr,
    /// Shared application ports (tests may seed busy agents via the agent repo).
    pub deps: Deps,
    /// Connector double shared with the server.
    pub connector: Arc<FakeConnector>,
    /// Process-wide agent service (tests may drive status transitions).
    pub agents: Arc<AgentService>,
    /// Provider limit timers / resume-now.
    pub limits: Arc<LimitService>,
    /// Mailbox service shared with the server.
    pub mailbox: Arc<MailboxService>,
    /// Command queue service shared with the server.
    pub commands: Arc<CommandService>,
    /// Resource governor shared with the server.
    pub governor: Arc<kas_app::ResourceGovernor>,
    /// Storage service shared with the server.
    pub storage: Arc<kas_app::StorageService>,
    /// Planted storage scan snapshot.
    pub storage_scanner: Arc<kas_app::testing::FakeStorageScanner>,
    /// Scripted command runner behind [`Self::commands`].
    pub command_runner: Arc<FakeCommandRunner>,
    /// Model discovery double (for refresh_models tests).
    pub discovery: Arc<FakeModelDiscovery>,
    /// Provider setup probe double.
    pub setup_probe: Arc<ScriptedProviderSetup>,
    /// Settings repo (chosen binaries).
    pub settings_repo: Arc<FakeSettingsRepo>,
    /// Secret store (API keys for Ready).
    pub secrets: Arc<InMemorySecretStore>,
    /// Memory fakes behind the test embedder switch.
    pub memory_fakes: MemoryFakes,
    /// In-memory plan repo shared with the server.
    pub plans: Arc<FakePlanRepo>,
    /// Rules service shared with the server (tests seed proposals here).
    pub rules: Arc<RulesService>,
    /// Context packs and assignment snapshots shared with the server.
    pub context: Arc<ContextService>,
    /// Work reports and the project feed shared with the server.
    pub reports: Arc<kas_app::ReportService>,
    /// Autonomy policy and stop conditions shared with the server.
    pub autonomy: Arc<kas_app::AutonomyService>,
    /// Coordinator questions shared with the server.
    pub questions: Arc<kas_app::QuestionService>,
    /// Settings changesets shared with the server.
    pub changesets: Arc<kas_app::ChangesetService>,
    /// Onboarding service shared with the server.
    pub onboarding: Arc<kas_app::OnboardingService>,
    /// Scripted repo detector for onboarding tests.
    pub repo_detector: Arc<kas_app::testing::FakeRepoDetector>,
    /// Planted `.env*` files for scan/import tests.
    pub secret_files: Arc<kas_app::testing::FakeEnvFiles>,
    /// File that stores `{ "semantic_search": bool }` for this harness.
    pub semantic_settings: PathBuf,
    /// Shutdown handle wired into graceful serve.
    pub shutdown: crate::ShutdownHandle,
    /// In-memory merge-queue rows tests may seed.
    pub merge_entries: Arc<kas_app::testing::FakeMergeQueueRepo>,
    /// Scripted forge client behind the harness forge service.
    pub forge_client: Arc<kas_app::testing::FakeForge>,
    /// In-memory forge links tests may seed.
    pub forge_links: Arc<kas_app::testing::FakeForgeLinkRepo>,
    /// Double behind the project archive ports.
    pub archive: Arc<super::FakeArchive>,
    /// Remote device service shared with the server.
    pub remote: Arc<kas_app::RemoteAccessService>,
    /// Template service shared with the server.
    pub templates: Arc<kas_app::TemplateService>,
    /// Recording git cloner behind template imports.
    pub template_cloner: Arc<kas_app::testing::FakeRepoCloner>,
    /// In-memory files behind the transfer service.
    pub transfer_files: Arc<kas_app::testing::FakeTransferFiles>,
}
