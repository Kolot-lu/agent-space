//! MCP test fixture wiring.

#![allow(clippy::expect_used, clippy::unwrap_used, dead_code)]

use kas_app::RulesService;
use kas_app::ports::{
    ChangesetRepo, FeedRepo, MemoryRepo, OnboardingRepo, RepoDetector, RepoFiles, RuleRepo,
};
use kas_app::ports::{CommandRunner, PlanRepo, ProgressParsers, SystemLoad, SystemMonitor};
use kas_app::services::MemoryService;
use kas_app::testing::utc_limit_service;
use kas_app::testing::{
    FakeArtifactFetcher, FakeChangesetRepo, FakeCommandRunner, FakeConnector, FakeInstallPlanner,
    FakeModelCatalogRepo, FakeModelDiscovery, FakeOnboardingRepo, FakeOutputBytesRepo,
    FakePlanRepo, FakeProgressParsers, FakeQuestionRepo, FakeRepoDetector, FakeReviewRepo,
    FakeRuleRepo, FakeSecretRepo, FakeSettingsRepo, FakeStorageScanner, FakeSystemMonitor,
    FakeUsageRepo, FakeWorkspace, FixedClock, InMemoryAutonomyRepo, InMemoryFeedRepo,
    InMemoryReportRepo, InMemorySecretStore, MemoryFakes, RecordingDeliverer, RecordingEventBus,
    ScriptedProviderSetup, fake_context_service, manual_governor, memory_deps, sample_model,
    write_bare_git_dir,
};
use kas_app::{
    AgentService, AutonomyService, ChangesetService, ChangesetTargets, CommandDeps, CommandLimits,
    CommandService, EventBus, LimitService, MailboxService, MessageDeliverer, ModelCatalogRepo,
    ModelCatalogService, ModelOption, OnboardingService, PlanService, ProjectService,
    ProviderInstallPorts, ProviderSetupService, QuestionPolicy, QuestionRepo, QuestionService,
    ReportService, ReviewRepo, ReviewerService, SecretStore, SecretsService, SettingsRepo,
    SettingsService, StatsService, StorageService, UsageRepo, UsageService,
};
use kas_domain::{
    AgentId, AgentKind, AgentName, ModelChoice, ModelDefaults, ModelId, PermissionMode,
    ProjectName, ProviderId, RoleName,
};
use kas_mcp::{McpApp, McpCaller, TokenRegistry, ToolsetKind};
use std::sync::Arc;
use time::{Duration, OffsetDateTime, UtcOffset};

pub(crate) struct Fixture {
    pub tokens: Arc<TokenRegistry>,
    pub app: McpApp,
    pub agents: Arc<AgentService>,
    pub limits: Arc<LimitService>,
    pub commands: Arc<CommandService>,
    pub command_runner: Arc<FakeCommandRunner>,
    pub storage: Arc<StorageService>,
    pub storage_scanner: Arc<FakeStorageScanner>,
    pub project_root: std::path::PathBuf,
    pub settings: Arc<SettingsService>,
    pub bus: Arc<RecordingEventBus>,
    pub project_id: kas_domain::ProjectId,
    pub coord_id: AgentId,
    pub worker_id: AgentId,
    pub memory_fakes: MemoryFakes,
    pub detector: Arc<FakeRepoDetector>,
    pub usage_repo: Arc<dyn UsageRepo>,
    pub output_bytes: Arc<FakeOutputBytesRepo>,
    pub templates: Arc<kas_app::TemplateService>,
    pub preview_listening: Arc<kas_app::testing::FakeListening>,
    pub preview_procs: Arc<kas_app::testing::FakeProcesses>,
    pub preview_roots: Arc<kas_app::testing::FakeAgentRoots>,
    pub preview_taker: Arc<kas_app::testing::FakeScreenshotTaker>,
    pub merge_entries: Arc<kas_app::testing::FakeMergeQueueRepo>,
    pub forge_links: Arc<kas_app::testing::FakeForgeLinkRepo>,
    pub forge_client: Arc<kas_app::testing::FakeForge>,
    pub connector: Arc<FakeConnector>,
    /// Stored discovered catalogs read by both `list_models` and the settings checks.
    pub model_catalogs: Arc<FakeModelCatalogRepo>,
    pub _git: tempfile::TempDir,
}

pub(crate) fn settings_model(provider: &str, model: &str) -> ModelChoice {
    ModelChoice {
        provider: ProviderId::new(provider).unwrap(),
        model: ModelId::new(model).unwrap(),
        reasoning_effort: None,
    }
}

pub(crate) fn register_catalog(connector: &FakeConnector, provider: &str, models: &[&str]) {
    let id = ProviderId::new(provider).unwrap();
    connector.register_provider(id.clone(), true);
    connector.set_models(
        id,
        models
            .iter()
            .map(|model| ModelOption {
                id: ModelId::new(*model).unwrap(),
                display_name: None,
                reasoning_efforts: Vec::new(),
            })
            .collect(),
    );
}

pub(crate) fn model_catalog(
    connector: &Arc<FakeConnector>,
    bus: &Arc<RecordingEventBus>,
    providers_root: &str,
    catalogs: &Arc<FakeModelCatalogRepo>,
) -> Arc<ModelCatalogService> {
    let settings_repo = Arc::new(FakeSettingsRepo::new());
    let setup = Arc::new(ProviderSetupService::new(
        Arc::clone(connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::new(ScriptedProviderSetup::new()) as Arc<dyn kas_app::ProviderSetup>,
        Arc::new(InMemorySecretStore::new()) as Arc<dyn SecretStore>,
        Arc::clone(&settings_repo) as Arc<dyn SettingsRepo>,
        Arc::clone(bus) as Arc<dyn EventBus>,
        ProviderInstallPorts {
            planner: Arc::new(FakeInstallPlanner::new()),
            fetcher: Arc::new(FakeArtifactFetcher::new()),
            providers_root: std::env::temp_dir().join(providers_root),
        },
    ));
    Arc::new(ModelCatalogService::new(
        Arc::clone(connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::clone(catalogs) as Arc<dyn ModelCatalogRepo>,
        Arc::new(FakeModelDiscovery::new()) as Arc<dyn kas_app::ModelDiscovery>,
        setup,
        Arc::new(FixedClock::new(
            OffsetDateTime::UNIX_EPOCH + Duration::hours(1),
        )) as Arc<dyn kas_app::Clock>,
        Arc::clone(bus) as Arc<dyn EventBus>,
    ))
}

fn insert_token(
    tokens: &TokenRegistry,
    token: &str,
    agent_id: AgentId,
    project_id: kas_domain::ProjectId,
    toolset: ToolsetKind,
) {
    tokens
        .insert(
            token,
            McpCaller {
                agent_id,
                project_id,
                toolset,
            },
        )
        .unwrap();
}

pub(crate) async fn fixture(workspace_leaf: &str) -> Fixture {
    fixture_with_log_caps(workspace_leaf, None).await
}

/// Fixture whose run logs roll at small byte caps (truncation tests).
#[allow(clippy::too_many_lines)]
pub(crate) async fn fixture_with_log_caps(
    workspace_leaf: &str,
    log_caps: Option<(u64, u64)>,
) -> Fixture {
    let bus = Arc::new(RecordingEventBus::new());
    let connector = Arc::new(FakeConnector::new());
    register_catalog(&connector, "claude", &["opus"]);
    register_catalog(&connector, "fake", &["resolved-worker", "role-model"]);
    let workspace = Arc::new(FakeWorkspace::new(
        std::env::temp_dir().join(workspace_leaf),
    ));
    let workspace_port = Arc::clone(&workspace) as Arc<dyn kas_app::Workspace>;
    let deps = memory_deps(
        Arc::clone(&bus) as Arc<dyn EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::clone(&workspace_port),
    );
    let mailbox = Arc::new(MailboxService::new(
        deps.clone(),
        Arc::new(RecordingDeliverer::new()) as Arc<dyn MessageDeliverer>,
    ));
    let agents = Arc::new(AgentService::new(deps.clone(), Arc::clone(&mailbox)));
    let git = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(git.path(), "main");
    let project = ProjectService::new(deps.clone())
        .create(kas_app::NewProject {
            name: ProjectName::new("Demo").unwrap(),
            root: git.path().to_path_buf(),
            description: None,
            icon: kas_domain::ProjectIcon::Monogram,
        })
        .await
        .unwrap();
    let coord = agents
        .spawn(
            project.id(),
            AgentName::new("coord").unwrap(),
            RoleName::new("lead").unwrap(),
            AgentKind::Coordinator,
            sample_model(),
            PermissionMode::Manual,
        )
        .await
        .unwrap();
    let worker = agents
        .spawn(
            project.id(),
            AgentName::new("worker").unwrap(),
            RoleName::new("core").unwrap(),
            AgentKind::Worker,
            sample_model(),
            PermissionMode::Manual,
        )
        .await
        .unwrap();
    let tokens = Arc::new(TokenRegistry::new());
    insert_token(
        &tokens,
        "tok-coord",
        coord.id(),
        project.id(),
        ToolsetKind::Coordinator,
    );
    insert_token(
        &tokens,
        "tok-worker",
        worker.id(),
        project.id(),
        ToolsetKind::Worker,
    );
    insert_token(
        &tokens,
        "tok",
        coord.id(),
        project.id(),
        ToolsetKind::Coordinator,
    );
    let model_catalogs = Arc::new(FakeModelCatalogRepo::new());
    let settings = Arc::new(
        SettingsService::load(
            Arc::new(FakeSettingsRepo::new()),
            Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
            Arc::clone(&bus) as Arc<dyn EventBus>,
            ModelDefaults {
                coordinator: settings_model("claude", "opus"),
                worker: settings_model("fake", "resolved-worker"),
            },
        )
        .await
        .expect("load settings")
        .with_model_catalogs(Arc::clone(&model_catalogs) as Arc<dyn ModelCatalogRepo>),
    );
    let catalog = model_catalog(&connector, &bus, "kas-mcp-test-providers", &model_catalogs);
    let output_bytes = Arc::new(FakeOutputBytesRepo::new());
    let (commands, command_runner, governor) = mcp_command_service(
        &deps,
        &agents,
        &bus,
        log_caps,
        Arc::clone(&output_bytes) as Arc<dyn kas_app::ports::OutputBytesRepo>,
    );
    let (storage, storage_scanner) = super::mcp_storage::mcp_storage_service(
        &deps,
        Arc::clone(&workspace_port),
        Arc::clone(&governor),
    );
    agents.bind_commands(&commands);
    agents.bind_storage(Arc::clone(&storage));
    let overlap_notes = Arc::new(RecordingDeliverer::new());
    let overlap = kas_app::OverlapService::new(deps.clone(), overlap_notes);
    let checkpoints =
        kas_app::CheckpointService::new(deps.clone(), Arc::clone(&agents), Arc::clone(&mailbox));
    let review = kas_app::ReviewService::new(deps.clone(), Arc::clone(&mailbox))
        .with_checkpoints(Arc::clone(&checkpoints));
    let limits = utc_limit_service(deps.clone(), Arc::clone(&agents), Arc::clone(&mailbox));
    let memory_fakes = MemoryFakes::new();
    let plan_repo = Arc::new(FakePlanRepo::new()) as Arc<dyn PlanRepo>;
    let memory = Arc::new(
        MemoryService::new(deps.clone(), memory_fakes.deps()).with_plans(Arc::clone(&plan_repo)),
    );
    let fake_rules = FakeRuleRepo::new(Arc::clone(&memory_fakes.records) as Arc<dyn MemoryRepo>);
    let rules = Arc::new(
        RulesService::new(
            deps.clone(),
            memory_fakes.deps(),
            Arc::new(fake_rules) as Arc<dyn RuleRepo>,
        )
        .with_plans(Arc::clone(&plan_repo)),
    );
    let context = fake_context_service(
        deps.clone(),
        Arc::clone(&memory),
        Arc::clone(&plan_repo),
        Arc::clone(&rules),
        Arc::clone(&mailbox),
    );
    let plan = Arc::new(PlanService::new(
        deps.clone(),
        plan_repo,
        Arc::clone(&memory_fakes.records) as Arc<dyn MemoryRepo>,
    ));
    let report_deps = deps.clone();
    let report_mailbox = Arc::clone(&mailbox);
    let feed: Arc<dyn kas_app::ports::FeedRepo> = Arc::new(InMemoryFeedRepo::new());
    let autonomy = AutonomyService::new(
        report_deps.clone(),
        Arc::new(InMemoryAutonomyRepo::new()),
        Arc::clone(&feed),
        Arc::new(RecordingDeliverer::new()),
    );
    let review = review.with_autonomy(Arc::clone(&autonomy));
    let (merge_queue, merge_entries) =
        super::merge_queue::bind_merge_queue(&deps, &commands, &mailbox, &review);
    let secret_repo = Arc::new(FakeSecretRepo::new());
    let secret_store = Arc::new(InMemorySecretStore::new());
    let secrets = Arc::new(SecretsService::new(
        deps.clone(),
        secret_repo,
        secret_store as Arc<dyn SecretStore>,
    ));
    let forge_links = Arc::new(kas_app::testing::FakeForgeLinkRepo::new());
    let forge_client = Arc::new(kas_app::testing::FakeForge::new());
    forge_client.seed_suite();
    let forge = kas_app::ForgeService::new(
        deps.clone(),
        Arc::clone(&forge_links) as Arc<dyn kas_app::ForgeLinkRepo>,
        Arc::clone(&secrets),
        kas_app::ForgeClients::single(Arc::clone(&forge_client) as Arc<dyn kas_app::ForgeClient>),
        Arc::new(kas_app::TokioDelay),
    );
    forge.bind_review(Arc::clone(&review));
    let changeset_deps = deps.clone();
    let changeset_feed: Arc<dyn FeedRepo> = Arc::clone(&feed);
    let question_deps = deps.clone();
    let question_mailbox = Arc::clone(&mailbox);
    let question_memory = Arc::clone(&memory);
    let question_rules = Arc::clone(&rules);
    let question_feed: Arc<dyn FeedRepo> = Arc::clone(&feed);
    let context_bind = Arc::clone(&context);
    let app = McpApp::new(
        deps,
        Arc::clone(&agents),
        mailbox,
        Arc::clone(&commands),
        governor,
        Arc::clone(&storage),
        overlap,
        Arc::clone(&settings),
        catalog.clone(),
        review.clone(),
        merge_queue,
        checkpoints.clone(),
        Arc::clone(&limits),
        Arc::clone(&memory),
        context,
        UtcOffset::UTC,
    )
    .with_plan(plan)
    .with_rules(Arc::clone(&rules));
    let reports = Arc::new(ReportService::new(
        report_deps.clone(),
        Arc::new(InMemoryReportRepo::new()),
        Arc::clone(&feed),
        report_mailbox.clone(),
        app.tasks().clone(),
    ));
    reports.bind_autonomy(Arc::clone(&autonomy));
    let reviewer = ReviewerService::new(
        report_deps.clone(),
        Arc::new(FakeReviewRepo::new()) as Arc<dyn ReviewRepo>,
        Arc::clone(&feed),
        Arc::clone(&report_mailbox),
        Arc::clone(&autonomy),
    );
    reports.bind_reviewer(Arc::clone(&reviewer));
    review.bind_reviewer(Arc::clone(&reviewer));
    reviewer.bind(
        Arc::clone(&agents),
        Arc::clone(&review),
        Arc::clone(&catalog),
        Arc::clone(&rules),
        Arc::clone(&checkpoints),
    );
    let usage_repo =
        Arc::new(FakeUsageRepo::with_tasks(Arc::clone(&report_deps.tasks))) as Arc<dyn UsageRepo>;
    let usage = UsageService::new(
        report_deps.clone(),
        Arc::clone(&usage_repo),
        Arc::clone(&feed),
        UtcOffset::UTC,
    );
    let stats = StatsService::new(report_deps.clone(), Arc::clone(&usage_repo));
    stats.bind_settings(&settings);
    usage.bind_agents(&agents);
    agents.bind_usage(Arc::clone(&usage));
    reports.bind_usage(Arc::clone(&usage));
    reviewer.bind_usage(Arc::clone(&usage));
    agents.bind_reports(Arc::clone(&reports));
    let detector = Arc::new(FakeRepoDetector::new());
    let tooling_repo = Arc::new(kas_app::testing::FakeToolingRepo::new());
    let tooling = Arc::new(kas_app::testing::tooling_on_fakes(
        changeset_deps.clone(),
        Arc::clone(&tooling_repo) as Arc<dyn kas_app::ports::ToolingRepo>,
        Arc::new(kas_app::testing::FakeRepoFiles::new()),
        Arc::clone(&secrets),
    ));
    agents.bind_tooling(Arc::clone(&tooling));
    context_bind.bind_tooling(Arc::clone(&tooling));
    let changesets = ChangesetService::new(
        changeset_deps.clone(),
        Arc::new(FakeChangesetRepo::new()) as Arc<dyn ChangesetRepo>,
        changeset_feed,
        ChangesetTargets {
            settings: Arc::clone(&settings),
            rules: Arc::clone(&rules),
            memory: Arc::clone(&memory),
            secrets: Arc::clone(&secrets),
            autonomy: Arc::clone(&autonomy),
            agents: Arc::clone(&agents),
            tooling: Arc::clone(&tooling),
            plan: kas_app::PlanSlot::default(),
        },
    );
    let onboarding = OnboardingService::new(
        changeset_deps,
        Arc::clone(&changesets),
        Arc::clone(&detector) as Arc<dyn RepoDetector>,
        Arc::new(FakeOnboardingRepo::new()) as Arc<dyn OnboardingRepo>,
        Arc::clone(&memory_fakes.files) as Arc<dyn RepoFiles>,
        Arc::new(RecordingDeliverer::new()) as Arc<dyn MessageDeliverer>,
    );
    let questions = QuestionService::with_policy(
        question_deps,
        Arc::new(FakeQuestionRepo::new()) as Arc<dyn QuestionRepo>,
        question_feed,
        question_mailbox,
        question_memory,
        question_rules,
        QuestionPolicy {
            wait: std::time::Duration::from_secs(8),
            ..QuestionPolicy::default()
        },
    );
    let templates = super::templates::service(
        app.deps().clone(),
        tooling_repo,
        super::templates::Targets {
            rules: Arc::clone(&rules),
            settings: Arc::clone(&settings),
            autonomy: Arc::clone(&autonomy),
            secrets: Arc::clone(&secrets),
            changesets: Arc::clone(&changesets),
        },
    );
    let preview_listening = Arc::new(kas_app::testing::FakeListening::default());
    let preview_procs = Arc::new(kas_app::testing::FakeProcesses::default());
    let preview_roots = Arc::new(kas_app::testing::FakeAgentRoots::default());
    let preview = kas_app::PreviewService::new(
        app.deps().clone(),
        kas_app::PreviewPorts {
            listening: Arc::clone(&preview_listening) as _,
            procs: Arc::clone(&preview_procs) as _,
            roots: Arc::clone(&preview_roots) as _,
        },
        kas_app::Exclusions::new(None, []),
    );
    let preview_taker = Arc::new(kas_app::testing::FakeScreenshotTaker::default());
    preview.attach_screenshots(kas_app::ScreenshotPorts {
        repo: Arc::new(kas_app::testing::InMemoryPreviewRepo::new()),
        taker: Arc::clone(&preview_taker) as _,
        device_name: "test-device".into(),
    });
    let app = app
        .with_preview(preview)
        .with_templates(Arc::clone(&templates))
        .with_reports(reports)
        .with_autonomy(autonomy)
        .with_secrets(secrets)
        .with_changesets(changesets)
        .with_tooling(tooling)
        .with_usage(usage)
        .with_stats(stats)
        .with_onboarding(onboarding)
        .with_questions(questions)
        .with_reviewer(reviewer)
        .with_forge(forge);
    Fixture {
        tokens,
        app,
        agents,
        limits,
        commands,
        command_runner,
        storage,
        storage_scanner,
        project_root: git.path().to_path_buf(),
        settings,
        bus,
        project_id: project.id(),
        coord_id: coord.id(),
        worker_id: worker.id(),
        memory_fakes,
        detector,
        usage_repo,
        output_bytes,
        templates,
        preview_listening,
        preview_procs,
        preview_roots,
        preview_taker,
        merge_entries,
        forge_links,
        forge_client,
        connector,
        model_catalogs,
        _git: git,
    }
}

fn mcp_command_service(
    deps: &kas_app::Deps,
    agents: &Arc<AgentService>,
    bus: &Arc<RecordingEventBus>,
    log_caps: Option<(u64, u64)>,
    output_bytes: Arc<dyn kas_app::ports::OutputBytesRepo>,
) -> (
    Arc<CommandService>,
    Arc<FakeCommandRunner>,
    Arc<kas_app::ResourceGovernor>,
) {
    let runner = Arc::new(FakeCommandRunner::new());
    let monitor = Arc::new(FakeSystemMonitor::new());
    monitor.set_load(SystemLoad {
        ram_used_percent: 42,
        ram_total_bytes: 32 << 30,
        ram_available_bytes: 18 << 30,
        swap_used_percent: 1,
        cpu_percent: 18,
        sampled_at: OffsetDateTime::UNIX_EPOCH + Duration::minutes(3),
    });
    let settings = Arc::new(FakeSettingsRepo::new()) as Arc<dyn SettingsRepo>;
    let governor = manual_governor(Arc::clone(&settings), CommandLimits::default());
    let parsers = Arc::new(FakeProgressParsers::new()) as Arc<dyn ProgressParsers>;
    let deliverer = Arc::clone(agents) as Arc<dyn MessageDeliverer>;
    let run_logs = Arc::new(match log_caps {
        Some((max_bytes, tail_bytes)) => {
            kas_app::testing::FakeRunLogStore::with_caps(max_bytes, tail_bytes)
        }
        None => kas_app::testing::FakeRunLogStore::new(),
    });
    let service = CommandService::new(
        CommandDeps {
            clock: Arc::clone(&deps.clock),
            ids: Arc::clone(&deps.ids),
            bus: Arc::clone(bus) as Arc<dyn EventBus>,
            agents: Arc::clone(&deps.agents),
            projects: Arc::clone(&deps.projects),
            deliverer,
            runner: Arc::clone(&runner) as Arc<dyn CommandRunner>,
            monitor: monitor as Arc<dyn SystemMonitor>,
            parsers,
            settings,
            storage: None,
            run_logs: Some(run_logs as Arc<dyn kas_app::RunLogStore>),
            output_bytes: Some(output_bytes),
            journal: None,
            history: None,
        },
        Arc::clone(&governor),
    );
    (service, runner, governor)
}

/// Creates a second project named `Other` with its own git temp dir.
pub(crate) async fn create_other_project(fx: &Fixture) -> (tempfile::TempDir, kas_domain::Project) {
    let other_git = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(other_git.path(), "main");
    let other = fx
        .app
        .projects()
        .create(kas_app::testing::monogram_new_project(
            "Other",
            other_git.path().to_path_buf(),
        ))
        .await
        .expect("other project");
    (other_git, other)
}
