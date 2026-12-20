//! Live `/ui` WebSocket harness for integration tests.

use super::semantic::{test_semantic_status, test_semantic_switch};
use super::{
    TestCommands, TestStorage, fake_doctor_runner, test_agent_service, test_command_service,
    test_storage_service,
};
use crate::{DaemonIdentity, MemoryService, ShutdownHandle, UiServer};
use kas_app::ports::EmbedderStatus;
use kas_app::ports::{MemoryRepo, PlanRepo, RuleRepo};
use kas_app::testing::{
    FakeBackupStore, FakeCommandRunner, FakeConnector, FakeModelCatalogRepo, FakeModelDiscovery,
    FakePlanRepo, FakeRuleRepo, FakeSettingsRepo, FakeWorkspace, InMemorySecretStore, MemoryFakes,
    ScriptedProviderSetup, fake_context_service, memory_deps, utc_limit_service,
};
use kas_app::{
    AgentService, BroadcastEventBus, CommandService, ContextService, DataService, Deps, EventBus,
    LimitService, MailboxService, ModelCatalogService, ProviderSetupService, SecretStore,
    SettingsRepo,
};
use kas_app::{PlanService, RulesService};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::net::TcpListener;

/// Live `/ui` test server handles.
pub struct UiHarness {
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
    /// Planted `.env*` files for scan/import tests.
    pub secret_files: Arc<kas_app::testing::FakeEnvFiles>,
    /// File that stores `{ "semantic_search": bool }` for this harness.
    pub semantic_settings: PathBuf,
    /// Shutdown handle wired into graceful serve.
    pub shutdown: ShutdownHandle,
}

/// Spawns a [`UiServer`] on a random localhost port with the given connector and token.
///
/// # Panics
/// Panics when binding or serving fails.
pub async fn serve_ui(token: &str, connector: Arc<FakeConnector>) -> UiHarness {
    let bus = Arc::new(BroadcastEventBus::new(64));
    let workspace_root = std::env::temp_dir().join(format!(
        "kas-server-ws-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let deps = memory_deps(
        Arc::clone(&bus) as Arc<dyn EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::new(FakeWorkspace::new(workspace_root.clone())),
    );
    let (agents, mailbox, coordinator, settings) = test_agent_service(deps.clone()).await;
    let limits = utc_limit_service(deps.clone(), Arc::clone(&agents), Arc::clone(&mailbox));
    let TestCommands {
        service: commands,
        runner: command_runner,
        monitor: _,
        governor,
    } = test_command_service(&deps, &mailbox);
    let TestStorage {
        service: storage,
        scanner: storage_scanner,
    } = test_storage_service(&deps, Arc::clone(&governor));
    agents.bind_storage(Arc::clone(&storage));
    let overlap = kas_app::OverlapService::new(deps.clone(), Arc::new(kas_app::NoopDeliverer) as _);
    let panic = kas_app::PanicService::new(Arc::clone(&agents), Arc::clone(&commands));
    let checkpoints =
        kas_app::CheckpointService::new(deps.clone(), Arc::clone(&agents), Arc::clone(&mailbox));
    let review = kas_app::ReviewService::new(deps.clone(), Arc::clone(&mailbox))
        .with_checkpoints(Arc::clone(&checkpoints));
    let timeline = kas_app::TimelineService::new(deps.clone(), Arc::clone(&commands));
    let reports = super::test_report_service(&deps, Arc::clone(&mailbox));
    agents.bind_reports(Arc::clone(&reports));
    let feed: Arc<dyn kas_app::ports::FeedRepo> =
        Arc::new(kas_app::testing::InMemoryFeedRepo::new());
    let autonomy = super::test_autonomy_service(&deps, feed);
    reports.bind_autonomy(Arc::clone(&autonomy));
    let review = review.with_autonomy(Arc::clone(&autonomy));
    let setup_probe = Arc::new(ScriptedProviderSetup::new());
    let settings_repo = Arc::new(FakeSettingsRepo::new());
    let data = DataService::new(
        Arc::new(FakeBackupStore::new(workspace_root.clone())),
        Arc::clone(&settings_repo) as Arc<dyn SettingsRepo>,
        Arc::clone(&deps.projects),
        Arc::clone(&deps.agents),
        9,
    );
    let secrets = Arc::new(InMemorySecretStore::new());
    let (secrets_service, secret_files) =
        super::test_secrets_service(&deps, Arc::clone(&secrets) as Arc<dyn SecretStore>);
    let memory_fakes = MemoryFakes::new();
    memory_fakes.embedder.set_status(EmbedderStatus::Disabled);
    let semantic_settings = workspace_root.join("memory").join("settings.json");
    let memory = Arc::new(MemoryService::new(deps.clone(), memory_fakes.deps()));
    let plans = Arc::new(FakePlanRepo::new());
    let plan = Arc::new(PlanService::new(
        deps.clone(),
        Arc::clone(&plans) as Arc<dyn PlanRepo>,
    ));
    let rules = Arc::new(
        RulesService::new(
            deps.clone(),
            memory_fakes.deps(),
            Arc::new(FakeRuleRepo::new(
                Arc::clone(&memory_fakes.records) as Arc<dyn MemoryRepo>
            )) as Arc<dyn RuleRepo>,
        )
        .with_plans(Arc::clone(&plans) as Arc<dyn PlanRepo>),
    );
    let context = fake_context_service(
        deps.clone(),
        Arc::clone(&memory),
        Arc::clone(&plans) as Arc<dyn PlanRepo>,
        Arc::clone(&rules),
        Arc::clone(&mailbox),
    );
    let questions = super::test_question_service(
        &deps,
        Arc::clone(&mailbox),
        Arc::clone(&memory),
        Arc::clone(&rules),
        Arc::new(kas_app::testing::InMemoryFeedRepo::new()) as Arc<dyn kas_app::ports::FeedRepo>,
    );
    let models_dir = workspace_root.join("models");
    let set_semantic_search = test_semantic_switch(
        Arc::clone(&memory_fakes.embedder),
        semantic_settings.clone(),
        models_dir.clone(),
        Arc::clone(&deps.bus),
    );
    let get_semantic_search = test_semantic_status(
        Arc::clone(&memory_fakes.embedder),
        semantic_settings.clone(),
        models_dir,
    );
    let setup = Arc::new(ProviderSetupService::new(
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::clone(&setup_probe) as Arc<dyn kas_app::ProviderSetup>,
        Arc::clone(&secrets) as Arc<dyn SecretStore>,
        Arc::clone(&settings_repo) as Arc<dyn SettingsRepo>,
        Arc::clone(&deps.bus),
        kas_app::ProviderInstallPorts {
            planner: Arc::new(kas_app::testing::FakeInstallPlanner::new())
                as Arc<dyn kas_app::InstallPlanner>,
            fetcher: Arc::new(kas_app::testing::FakeArtifactFetcher::new())
                as Arc<dyn kas_app::ArtifactFetcher>,
            providers_root: workspace_root.join("providers"),
        },
    ));
    let discovery = Arc::new(FakeModelDiscovery::new());
    let model_catalog = Arc::new(ModelCatalogService::new(
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::new(FakeModelCatalogRepo::new()) as Arc<dyn kas_app::ModelCatalogRepo>,
        Arc::clone(&discovery) as Arc<dyn kas_app::ModelDiscovery>,
        Arc::clone(&setup),
        Arc::clone(&deps.clock),
        Arc::clone(&deps.bus),
    ));
    let shutdown = ShutdownHandle::new();
    let app = UiServer::new(
        deps.clone(),
        Arc::clone(&agents),
        Arc::clone(&mailbox),
        coordinator,
        settings,
        crate::UiHost {
            commands: Arc::clone(&commands),
            panic,
            review,
            checkpoints,
            timeline,
            data,
            limits: Arc::clone(&limits),
            setup,
            model_catalog,
            memory,
            plan,
            rules: Arc::clone(&rules),
            context: Arc::clone(&context),
            governor: Arc::clone(&governor),
            storage: Arc::clone(&storage),
            overlap,
            reports: Arc::clone(&reports),
            autonomy: Arc::clone(&autonomy),
            secrets: Arc::clone(&secrets_service),
            questions: Arc::clone(&questions),
            set_semantic_search,
            get_semantic_search,
            doctor: fake_doctor_runner(),
            identity: DaemonIdentity::for_tests(),
            shutdown: shutdown.clone(),
        },
        token.to_owned(),
    )
    .router();
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let shutdown_wait = shutdown.clone();
    tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                shutdown_wait.wait().await;
            })
            .await
            .expect("serve");
    });
    UiHarness {
        url: format!("ws://{addr}/ui"),
        addr,
        deps,
        connector,
        agents,
        limits,
        mailbox,
        commands,
        governor,
        storage,
        storage_scanner,
        command_runner,
        discovery,
        setup_probe,
        settings_repo,
        secrets,
        memory_fakes,
        plans,
        rules,
        context,
        reports,
        autonomy,
        questions,
        secret_files,
        semantic_settings,
        shutdown,
    }
}
