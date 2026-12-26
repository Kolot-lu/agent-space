//! Process-wide service graph assembled during compose.

use super::Composed;
use super::wiring::build_mcp_surface;
use crate::doctor::collect_report_with_setup;
use crate::doctor_browser::browser_health;
use crate::update::UpdateRuntime;
use kas_app::services::{ContextService, MemoryService, RulesService};
use kas_app::{
    AgentService, AutonomyService, ChangesetService, CheckpointService, CommandService,
    CoordinatorService, DataService, Deps, LimitService, MailboxService, ModelCatalogService,
    OnboardingService, OverlapService, PanicService, PlanService, ProviderSetupService,
    ReportService, ResourceGovernor, ReviewService, ReviewerService, SecretsService,
    SettingsService, StatsService, StorageService, TimelineService, UsageService,
};
use kas_embed::SwitchableEmbedder;
use kas_mcp::TokenRegistry;
use kas_server::{DaemonIdentity, DoctorRunner, UiHost, UiServer};
use std::path::PathBuf;
use std::sync::Arc;
use time::UtcOffset;
use tokio::net::TcpListener;

/// Process-wide services built before mounting `/ui` and `/mcp`.
pub(super) struct AppServices {
    pub(super) agents: Arc<AgentService>,
    pub(super) mailbox: Arc<MailboxService>,
    pub(super) commands: Arc<CommandService>,
    pub(super) governor: Arc<ResourceGovernor>,
    pub(super) sessions: Arc<kas_app::SessionService>,
    pub(super) storage: Arc<StorageService>,
    pub(super) overlap: Arc<OverlapService>,
    pub(super) preview: Arc<kas_app::PreviewService>,
    pub(super) notify: Arc<kas_app::NotifyService>,
    pub(super) templates: Arc<kas_app::TemplateService>,
    pub(super) transfer: Arc<kas_app::TransferService>,
    pub(super) panic: Arc<PanicService>,
    pub(super) review: Arc<ReviewService>,
    pub(super) merge_queue: Arc<kas_app::MergeQueueService>,
    pub(super) checkpoints: Arc<CheckpointService>,
    pub(super) timeline: Arc<TimelineService>,
    pub(super) reports: Arc<ReportService>,
    pub(super) autonomy: Arc<AutonomyService>,
    pub(super) usage: Arc<UsageService>,
    pub(super) stats: Arc<StatsService>,
    pub(super) reviewer: Arc<ReviewerService>,
    pub(super) secrets: Arc<SecretsService>,
    pub(super) forge: Arc<kas_app::ForgeService>,
    pub(super) data: Arc<DataService>,
    pub(super) limits: Arc<LimitService>,
    pub(super) settings: Arc<SettingsService>,
    pub(super) provider_setup: Arc<ProviderSetupService>,
    pub(super) model_catalog: Arc<ModelCatalogService>,
    pub(super) memory: Arc<MemoryService>,
    pub(super) context: Arc<ContextService>,
    pub(super) rules: Arc<RulesService>,
    pub(super) questions: Arc<kas_app::QuestionService>,
    pub(super) plan: Arc<PlanService>,
    pub(super) plan_import: Arc<kas_app::PlanImportService>,
    pub(super) changesets: Arc<ChangesetService>,
    pub(super) onboarding: Arc<OnboardingService>,
    pub(super) tooling: Arc<kas_app::ToolingService>,
    pub(super) embedder: Arc<SwitchableEmbedder>,
    pub(super) data_dir: PathBuf,
    pub(super) coordinator: Arc<CoordinatorService>,
    pub(super) local_offset: UtcOffset,
    pub(super) processes: kas_runtime::ProcessTreeSpawner,
}

impl AppServices {
    pub(super) fn into_composed(
        self,
        deps: Deps,
        mcp_tokens: Arc<TokenRegistry>,
        listener: TcpListener,
        handshake: Handshake,
        remote: Arc<kas_app::RemoteAccessService>,
        update: UpdateRuntime,
    ) -> Composed {
        let shutdown = update.shutdown.clone();
        let mcp = build_mcp_surface(Arc::clone(&mcp_tokens), &deps, &self);
        super::preview::start(&self.preview, &shutdown);
        let doctor = doctor_runner(&deps, &self);
        let (set_semantic_search, get_semantic_search) =
            crate::semantic_search::wire_semantic_search(
                self.data_dir.clone(),
                Arc::clone(&self.embedder),
                Arc::clone(&deps.bus),
            );
        let server = UiServer::new(
            deps.clone(),
            Arc::clone(&self.agents),
            Arc::clone(&self.mailbox),
            Arc::clone(&self.coordinator),
            Arc::clone(&self.settings),
            UiHost {
                commands: Arc::clone(&self.commands),
                panic: Arc::clone(&self.panic),
                review: Arc::clone(&self.review),
                checkpoints: Arc::clone(&self.checkpoints),
                timeline: Arc::clone(&self.timeline),
                data: Arc::clone(&self.data),
                limits: Arc::clone(&self.limits),
                setup: Arc::clone(&self.provider_setup),
                model_catalog: Arc::clone(&self.model_catalog),
                memory: Arc::clone(&self.memory),
                plan: Arc::clone(&self.plan),
                rules: Arc::clone(&self.rules),
                context: Arc::clone(&self.context),
                governor: Arc::clone(&self.governor),
                sessions: Arc::clone(&self.sessions),
                storage: Arc::clone(&self.storage),
                overlap: Arc::clone(&self.overlap),
                preview: Arc::clone(&self.preview),
                notify: Arc::clone(&self.notify),
                templates: Arc::clone(&self.templates),
                transfer: Arc::clone(&self.transfer),
                merge_queue: Arc::clone(&self.merge_queue),
                forge: Arc::clone(&self.forge),
                reports: Arc::clone(&self.reports),
                autonomy: Arc::clone(&self.autonomy),
                secrets: Arc::clone(&self.secrets),
                questions: Arc::clone(&self.questions),
                changesets: Arc::clone(&self.changesets),
                onboarding: Arc::clone(&self.onboarding),
                tooling: Arc::clone(&self.tooling),
                usage: Arc::clone(&self.usage),
                stats: Arc::clone(&self.stats),
                reviewer: Arc::clone(&self.reviewer),
                remote,
                update: Arc::clone(&update.service),
                folders: Arc::new(
                    kas_server::DeviceFolders::new(home_dir())
                        .with_cloner(Arc::new(kas_runtime::GitRepoCloner::new()))
                        .with_git_setup(Arc::new(kas_runtime::SystemGitSetup::new())),
                ),
                set_semantic_search,
                get_semantic_search,
                doctor,
                identity: handshake.identity,
                shutdown: shutdown.clone(),
            },
            handshake.ui_token,
        );
        Composed {
            deps,
            agents: self.agents,
            mailbox: self.mailbox,
            commands: self.commands,
            governor: self.governor,
            settings: self.settings,
            provider_setup: self.provider_setup,
            model_catalog: self.model_catalog,
            memory: self.memory,
            context: self.context,
            plan: self.plan,
            questions: self.questions,
            changesets: self.changesets,
            onboarding: self.onboarding,
            forge: self.forge,
            mcp_tokens,
            listener,
            shutdown,
            update,
            iroh: None,
            processes: self.processes,
            server,
            mcp,
        }
    }
}

/// The daemon user's home folder (`HOME`, or `USERPROFILE` on Windows).
fn home_dir() -> std::path::PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map_or_else(std::path::PathBuf::new, std::path::PathBuf::from)
}

fn doctor_runner(deps: &Deps, services: &AppServices) -> DoctorRunner {
    let connector = Arc::clone(&deps.connector);
    let setup = Arc::clone(&services.provider_setup);
    let preview = Arc::clone(&services.preview);
    Arc::new(move || {
        let connector = Arc::clone(&connector);
        let setup = Arc::clone(&setup);
        let preview = Arc::clone(&preview);
        Box::pin(async move {
            let mut report =
                collect_report_with_setup(connector.as_ref(), Some(setup.as_ref())).await;
            report.tools.push(browser_health(&preview).await);
            report
        })
    })
}

/// What the UI handshake checks and announces.
pub(super) struct Handshake {
    /// Bearer token UI clients must send.
    pub(super) ui_token: String,
    /// Identity in the welcome frame.
    pub(super) identity: DaemonIdentity,
}

/// This process's identity for the welcome frame; the start time is now.
pub(super) fn identity(started_by: kas_server::StartedBy) -> DaemonIdentity {
    let started_at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        });
    DaemonIdentity {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        build_id: crate::process_identity(),
        started_by,
        started_at_ms,
    }
}
