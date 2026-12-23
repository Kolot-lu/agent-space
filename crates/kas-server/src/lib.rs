//! HTTP server: the MCP endpoint and the WebSocket UI API.
//!
//! Serves the HTTP surface: the MCP endpoint and the WebSocket UI API. Mapping between
//! application types and `kas-protocol` DTOs lives only in this crate's mapping module. It does
//! not own domain rules or compose the process binary.

mod auth;
mod doctor;
mod error;
mod folders;
mod forward;
mod handle;
mod loopback;
mod mapping;
mod memory;
mod shutdown;
mod ui_ws;

#[cfg(feature = "testing")]
pub mod testing;

pub use doctor::DoctorRunner;
pub use error::ServerError;
pub use folders::DeviceFolders;
pub use forward::{ForwardAdmission, Revocation};
pub use loopback::require_loopback;
pub use memory::{GetSemanticSearch, SetSemanticSearch};
pub use shutdown::ShutdownHandle;

pub(crate) use kas_app::services::MemoryService;
use kas_app::{
    AgentService, AutonomyService, ChangesetService, CheckpointService, CommandService,
    ContextService, CoordinatorService, DataService, Deps, ForgeService, LimitService,
    MailboxService, MergeQueueService, ModelCatalogService, NotifyService, OnboardingService,
    OverlapService, PanicService, PlanService, PreviewService, ProviderSetupService,
    QuestionService, RemoteAccessService, ReportService, ResourceGovernor, ReviewService,
    ReviewerService, RulesService, SecretsService, SessionService, SettingsService, StatsService,
    StorageService, TemplateService, TimelineService, ToolingService, TransferService,
    UpdateService, UsageService,
};
use std::sync::Arc;
use ui_ws::UiState;

/// Identity strings shown in the UI handshake and diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaemonIdentity {
    /// Package version (`CARGO_PKG_VERSION`).
    pub version: String,
    /// Full process identity (`<git>+<mtime>:<size>`), compared by the UI to detect stale daemons.
    pub build_id: String,
}

impl DaemonIdentity {
    /// Builds identity strings for tests and local harnesses.
    #[must_use]
    pub fn for_tests() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            build_id: "test-build".to_owned(),
        }
    }
}

/// Daemon-injected pieces the UI socket needs besides the shared services.
pub struct UiHost {
    /// Per-device command queue (shared with MCP).
    pub commands: Arc<CommandService>,
    /// Device-wide panic (pause agents + stop commands).
    pub panic: Arc<PanicService>,
    /// Task review / approve-merge / send-back.
    pub review: Arc<ReviewService>,
    /// Task worktree checkpoints / rollback.
    pub checkpoints: Arc<CheckpointService>,
    /// Assembled task timeline read model.
    pub timeline: Arc<TimelineService>,
    /// Device-wide backups and restore staging.
    pub data: Arc<DataService>,
    /// Provider limit timers and resume-now.
    pub limits: Arc<LimitService>,
    /// Provider setup status, chosen binary and API keys.
    pub setup: Arc<ProviderSetupService>,
    /// Live / stored model catalogs.
    pub model_catalog: Arc<ModelCatalogService>,
    /// Project memory (index, search, records, status).
    pub memory: Arc<MemoryService>,
    /// Built-in plan graph, shared with `/mcp`.
    pub plan: Arc<PlanService>,
    /// Project rules, shared with `/mcp`.
    pub rules: Arc<RulesService>,
    /// Task context packs and assignment snapshots, shared with `/mcp`.
    pub context: Arc<ContextService>,
    /// Device profile, budget and Auto/Manual limits.
    pub governor: Arc<ResourceGovernor>,
    /// Agent session policy, idle sleep and the live-session cap.
    pub sessions: Arc<SessionService>,
    /// Project storage zone, cached reports and cleanup.
    pub storage: Arc<StorageService>,
    /// Overlap detection across active tasks.
    pub overlap: Arc<OverlapService>,
    /// Servers agents' processes listen on, for the Preview tab.
    pub preview: Arc<PreviewService>,
    /// OS-notification source and its event switches.
    pub notify: Arc<NotifyService>,
    /// Project templates, shared with `/mcp`.
    pub templates: Arc<TemplateService>,
    /// Per-repo merge queue.
    pub merge_queue: Arc<MergeQueueService>,
    /// GitHub / GitLab integration.
    pub forge: Arc<ForgeService>,
    /// Work reports and the project feed, shared with `/mcp`.
    pub reports: Arc<ReportService>,
    /// Per-project autonomy policy, stop conditions and resume.
    pub autonomy: Arc<AutonomyService>,
    /// Secret metadata, vault values and `.env*` import, shared with `/mcp`.
    pub secrets: Arc<SecretsService>,
    /// Coordinator questions, shared with `/mcp`.
    pub questions: Arc<QuestionService>,
    /// Settings changesets, shared with `/mcp`. Approve, reject and retry are UI-only.
    pub changesets: Arc<ChangesetService>,
    /// Project onboarding, shared with `/mcp`.
    pub onboarding: Arc<OnboardingService>,
    /// Project MCP servers, shared with `/mcp`.
    pub tooling: Arc<ToolingService>,
    /// Token usage ledger and standing budgets, shared with `/mcp`.
    pub usage: Arc<UsageService>,
    /// Model stats read model, shared with `/mcp`.
    pub stats: Arc<StatsService>,
    /// Optional reviewer agent for completed tasks.
    pub reviewer: Arc<ReviewerService>,
    /// Chunked, resumable file upload and download.
    pub transfer: Arc<TransferService>,
    /// Remote device pairing, permissions and audit.
    pub remote: Arc<RemoteAccessService>,
    /// Daemon self-update status and commands.
    pub update: Arc<UpdateService>,
    /// Folder browsing and cloning on this device.
    pub folders: Arc<DeviceFolders>,
    /// Persists the semantic-search flag and flips the embedder switch.
    pub set_semantic_search: SetSemanticSearch,
    /// Reads the device-wide semantic-search snapshot.
    pub get_semantic_search: GetSemanticSearch,
    /// Health report runner, so this crate never depends on the daemon.
    pub doctor: DoctorRunner,
    /// Process identity for the welcome frame.
    pub identity: DaemonIdentity,
    /// Signals graceful process shutdown when the UI asks.
    pub shutdown: ShutdownHandle,
}

/// Axum UI WebSocket server bound by the caller.
#[derive(Clone)]
pub struct UiServer {
    deps: Deps,
    agents: Arc<AgentService>,
    mailbox: Arc<MailboxService>,
    coordinator: Arc<CoordinatorService>,
    settings: Arc<SettingsService>,
    commands: Arc<CommandService>,
    panic: Arc<PanicService>,
    review: Arc<ReviewService>,
    checkpoints: Arc<CheckpointService>,
    timeline: Arc<TimelineService>,
    data: Arc<DataService>,
    limits: Arc<LimitService>,
    setup: Arc<ProviderSetupService>,
    model_catalog: Arc<ModelCatalogService>,
    memory: Arc<MemoryService>,
    plan: Arc<PlanService>,
    rules: Arc<RulesService>,
    context: Arc<ContextService>,
    governor: Arc<ResourceGovernor>,
    sessions: Arc<SessionService>,
    storage: Arc<StorageService>,
    overlap: Arc<OverlapService>,
    preview: Arc<PreviewService>,
    notify: Arc<NotifyService>,
    templates: Arc<TemplateService>,
    merge_queue: Arc<MergeQueueService>,
    forge: Arc<ForgeService>,
    reports: Arc<ReportService>,
    autonomy: Arc<AutonomyService>,
    secrets: Arc<SecretsService>,
    questions: Arc<QuestionService>,
    changesets: Arc<ChangesetService>,
    onboarding: Arc<OnboardingService>,
    tooling: Arc<ToolingService>,
    usage: Arc<UsageService>,
    stats: Arc<StatsService>,
    reviewer: Arc<ReviewerService>,
    transfer: Arc<TransferService>,
    remote: Arc<RemoteAccessService>,
    update: Arc<UpdateService>,
    folders: Arc<DeviceFolders>,
    set_semantic_search: SetSemanticSearch,
    get_semantic_search: GetSemanticSearch,
    doctor: DoctorRunner,
    identity: DaemonIdentity,
    shutdown: ShutdownHandle,
    archive_jobs: Arc<handle::ArchiveJobs>,
    token: Arc<str>,
}

impl UiServer {
    /// Creates a server that authenticates UI clients with `token`.
    ///
    /// `agents`, `mailbox`, `coordinator` and `settings` are the process-wide services (shared live
    /// sessions, coordinator lifecycle and model defaults), built once at the composition root and
    /// shared with every other surface (MCP) that needs the same sessions. `host` carries the
    /// command queue, setup service, doctor runner, build identity and shutdown handle so this
    /// crate never depends on kas-daemon types.
    #[must_use]
    pub fn new(
        deps: Deps,
        agents: Arc<AgentService>,
        mailbox: Arc<MailboxService>,
        coordinator: Arc<CoordinatorService>,
        settings: Arc<SettingsService>,
        host: UiHost,
        token: String,
    ) -> Self {
        Self {
            deps,
            agents,
            mailbox,
            coordinator,
            settings,
            commands: host.commands,
            panic: host.panic,
            review: host.review,
            checkpoints: host.checkpoints,
            timeline: host.timeline,
            data: host.data,
            limits: host.limits,
            setup: host.setup,
            model_catalog: host.model_catalog,
            memory: host.memory,
            plan: host.plan,
            rules: host.rules,
            context: host.context,
            governor: host.governor,
            sessions: host.sessions,
            storage: host.storage,
            overlap: host.overlap,
            preview: host.preview,
            notify: host.notify,
            templates: host.templates,
            merge_queue: host.merge_queue,
            forge: host.forge,
            reports: host.reports,
            autonomy: host.autonomy,
            secrets: host.secrets,
            questions: host.questions,
            changesets: host.changesets,
            onboarding: host.onboarding,
            tooling: host.tooling,
            usage: host.usage,
            stats: host.stats,
            reviewer: host.reviewer,
            transfer: host.transfer,
            remote: host.remote,
            update: host.update,
            folders: host.folders,
            set_semantic_search: host.set_semantic_search,
            get_semantic_search: host.get_semantic_search,
            doctor: host.doctor,
            identity: host.identity,
            shutdown: host.shutdown,
            archive_jobs: Arc::default(),
            token: Arc::from(token),
        }
    }

    /// Axum router with `GET /ui` websocket upgrade. Bind address chosen by caller.
    pub fn router(self) -> axum::Router {
        ui_ws::router(self.state())
    }

    /// A `/ui`-only router for bridged remote peers (iroh): the connection looks local to the
    /// socket layer, so it is treated as remote here and the token `Hello` is refused.
    pub fn bridge_router(&self) -> axum::Router {
        ui_ws::bridge_router(self.clone().state())
    }

    /// The checks every forward stream passes; the iroh path of the daemon uses the same ones.
    #[must_use]
    pub fn forward_admission(&self) -> Arc<ForwardAdmission> {
        Arc::new(ForwardAdmission::new(
            Arc::clone(&self.remote),
            Arc::clone(&self.preview),
            Arc::clone(&self.deps.bus),
        ))
    }

    fn state(self) -> UiState {
        UiState {
            forward: self.forward_admission(),
            deps: self.deps,
            agents: self.agents,
            mailbox: self.mailbox,
            commands: self.commands,
            panic: self.panic,
            review: self.review,
            checkpoints: self.checkpoints,
            timeline: self.timeline,
            data: self.data,
            limits: self.limits,
            coordinator: self.coordinator,
            settings: self.settings,
            setup: self.setup,
            model_catalog: self.model_catalog,
            memory: self.memory,
            plan: self.plan,
            rules: self.rules,
            context: self.context,
            governor: self.governor,
            sessions: self.sessions,
            storage: self.storage,
            overlap: self.overlap,
            preview: self.preview,
            notify: self.notify,
            templates: self.templates,
            merge_queue: self.merge_queue,
            forge: self.forge,
            reports: self.reports,
            autonomy: self.autonomy,
            secrets: self.secrets,
            questions: self.questions,
            changesets: self.changesets,
            onboarding: self.onboarding,
            tooling: self.tooling,
            usage: self.usage,
            stats: self.stats,
            reviewer: self.reviewer,
            transfer: self.transfer,
            remote: self.remote,
            update: self.update,
            folders: self.folders,
            set_semantic_search: self.set_semantic_search,
            get_semantic_search: self.get_semantic_search,
            doctor: self.doctor,
            identity: self.identity,
            shutdown: self.shutdown,
            archive_jobs: self.archive_jobs,
            token: self.token,
        }
    }
}
