//! Server bind helpers for provider setup WS tests.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::too_many_lines
)]

use kas_app::testing::{
    FakeArtifactFetcher, FakeConnector, FakeInstallPlanner, FakeProviderAuth, FakeSettingsRepo,
    FakeWorkspace, InMemorySecretStore, RecordingUrlOpener, ScriptedProviderSetup, memory_deps,
    write_bare_git_dir,
};
use kas_app::{
    BroadcastEventBus, EventBus, InstallPlanner, ProviderAuthPorts, ProviderInstallPorts,
    ProviderSetupService, SecretStore, SettingsRepo,
};
use kas_domain::ProviderId;
use kas_protocol::{ClientMessage, Command, PROTOCOL_VERSION, RequestId};
use kas_providers::{ProviderLaunchPrep, SearchRoots};
use kas_server::testing::{
    WsStream, connect, expect_agent_response, expect_project_response, expect_welcome, send_client,
    send_request,
};
use kas_server::{UiHost, UiServer};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

pub(crate) const API_KEY: &str = "placeholder-api-key";

pub(crate) async fn start_server() -> (WsStream, Arc<FakeConnector>) {
    let root = tempfile::tempdir().expect("temp");
    let connector = Arc::new(FakeConnector::new());
    connector.register_provider(ProviderId::new("claude").expect("id"), true);
    connector.register_provider(ProviderId::new("cursor").expect("id"), true);
    connector
        .register_planned("codex", "Codex")
        .expect("planned");
    let secrets = Arc::new(InMemorySecretStore::new());
    let settings = Arc::new(FakeSettingsRepo::new());
    let ws = bind_ui(
        root.path(),
        Arc::clone(&connector),
        secrets,
        settings,
        Arc::new(FakeInstallPlanner::new()) as Arc<dyn InstallPlanner>,
    )
    .await;
    (ws, connector)
}

pub(crate) struct UiBind {
    pub(crate) root: PathBuf,
    pub(crate) connector: Arc<FakeConnector>,
    pub(crate) secrets: Arc<InMemorySecretStore>,
    pub(crate) settings: Arc<FakeSettingsRepo>,
    pub(crate) planner: Arc<dyn InstallPlanner>,
    pub(crate) scripted: Arc<ScriptedProviderSetup>,
    pub(crate) auth: Arc<FakeProviderAuth>,
    pub(crate) opener: Arc<RecordingUrlOpener>,
}

pub(crate) async fn bind_ui(
    root: &Path,
    connector: Arc<FakeConnector>,
    secrets: Arc<InMemorySecretStore>,
    settings: Arc<FakeSettingsRepo>,
    planner: Arc<dyn InstallPlanner>,
) -> WsStream {
    bind_ui_parts(UiBind {
        root: root.to_path_buf(),
        connector,
        secrets,
        settings,
        planner,
        scripted: Arc::new(ScriptedProviderSetup::new()),
        auth: Arc::new(FakeProviderAuth::new()),
        opener: Arc::new(RecordingUrlOpener::new()),
    })
    .await
}

pub(crate) async fn bind_ui_parts(parts: UiBind) -> WsStream {
    let UiBind {
        root,
        connector,
        secrets,
        settings,
        planner,
        scripted,
        auth,
        opener,
    } = parts;
    let bus = Arc::new(BroadcastEventBus::new(64));
    let mut deps = memory_deps(
        Arc::clone(&bus) as Arc<dyn EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::new(FakeWorkspace::new(root.join("worktrees"))),
    );
    deps.launch = Arc::new(ProviderLaunchPrep::new(
        Arc::clone(&settings) as Arc<dyn SettingsRepo>,
        Arc::clone(&secrets) as Arc<dyn SecretStore>,
        SearchRoots::new(root.join("empty-home"), Vec::new()),
    ));
    let setup = Arc::new(
        ProviderSetupService::new(
            Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
            Arc::clone(&scripted) as Arc<dyn kas_app::ProviderSetup>,
            Arc::clone(&secrets) as Arc<dyn SecretStore>,
            Arc::clone(&settings) as Arc<dyn SettingsRepo>,
            Arc::clone(&deps.bus),
            ProviderInstallPorts {
                planner,
                fetcher: Arc::new(FakeArtifactFetcher::new()) as Arc<dyn kas_app::ArtifactFetcher>,
                providers_root: root.join("providers"),
            },
        )
        .with_auth(ProviderAuthPorts::new(
            Arc::clone(&auth) as Arc<dyn kas_app::ProviderAuth>,
            Arc::clone(&opener) as Arc<dyn kas_app::UrlOpener>,
        ))
        .with_sign_in_timing(Duration::from_millis(20), Duration::from_secs(2)),
    );
    let (agents, mailbox, coordinator, settings_service) =
        kas_server::testing::test_agent_service(deps.clone()).await;
    let commands_bundle = kas_server::testing::test_command_service(&deps, &mailbox);
    let commands = commands_bundle.service;
    let governor = commands_bundle.governor;
    let panic = kas_app::PanicService::new(Arc::clone(&agents), Arc::clone(&commands));
    let checkpoints =
        kas_app::CheckpointService::new(deps.clone(), Arc::clone(&agents), Arc::clone(&mailbox));
    let review = kas_app::ReviewService::new(deps.clone(), Arc::clone(&mailbox))
        .with_checkpoints(Arc::clone(&checkpoints));
    let (merge_queue, _) = kas_server::testing::test_merge_queue(
        &deps,
        Arc::clone(&commands),
        Arc::clone(&mailbox),
        &review,
    );
    let timeline = kas_app::TimelineService::new(deps.clone(), Arc::clone(&commands));
    let model_catalog = Arc::new(kas_app::ModelCatalogService::new(
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::new(kas_app::testing::FakeModelCatalogRepo::new()),
        Arc::new(kas_app::testing::FakeModelDiscovery::new()),
        Arc::clone(&setup),
        Arc::clone(&deps.clock),
        Arc::clone(&deps.bus),
    ));
    let data = kas_app::DataService::new(
        Arc::new(kas_app::testing::FakeBackupStore::new(root.clone())),
        Arc::clone(&settings) as Arc<dyn SettingsRepo>,
        Arc::clone(&deps.projects),
        Arc::clone(&deps.agents),
        9,
    );
    let limits = kas_app::testing::utc_limit_service(
        deps.clone(),
        Arc::clone(&agents),
        Arc::clone(&mailbox),
    );
    let bind_secrets = kas_server::testing::test_secrets_service(
        &deps,
        Arc::clone(&secrets) as Arc<dyn SecretStore>,
    )
    .0;
    let bind_forge = kas_server::testing::test_forge(&deps, Arc::clone(&bind_secrets), &review).0;
    let bind_autonomy = kas_server::testing::test_autonomy_service(
        &deps,
        Arc::new(kas_app::testing::InMemoryFeedRepo::new()),
    );
    let bind_tooling_repo = Arc::new(kas_app::testing::FakeToolingRepo::new());
    let bind_tooling = Arc::new(kas_app::testing::tooling_on_fakes(
        deps.clone(),
        Arc::clone(&bind_tooling_repo) as Arc<dyn kas_app::ports::ToolingRepo>,
        Arc::new(kas_app::testing::FakeRepoFiles::new()),
        Arc::clone(&bind_secrets),
    ));
    let bind_changesets =
        kas_server::testing::test_changeset_services(kas_server::testing::TestChangesetDeps {
            deps: deps.clone(),
            agents: Arc::clone(&agents),
            mailbox: Arc::clone(&mailbox),
            settings: Arc::clone(&settings_service),
            memory: test_memory(&deps),
            rules: test_rules(&deps),
            secrets: Arc::clone(&bind_secrets),
            autonomy: Arc::clone(&bind_autonomy),
            files: Arc::new(kas_app::testing::FakeRepoFiles::new()),
            tooling: Arc::clone(&bind_tooling),
        });
    let bind_rules = test_rules(&deps);
    let bind_templates =
        kas_server::testing::test_template_service(kas_server::testing::TestTemplateDeps {
            deps: deps.clone(),
            tooling: bind_tooling_repo as Arc<dyn kas_app::ports::ToolingRepo>,
            rules: bind_rules,
            settings: Arc::clone(&settings_service),
            autonomy: Arc::clone(&bind_autonomy),
            secrets: Arc::clone(&bind_secrets),
            changesets: Arc::clone(&bind_changesets.changesets),
        })
        .0;
    let update = kas_server::testing::test_update_service(&agents, &data).service;
    let host = UiHost {
        update,
        commands,
        panic,
        review,
        checkpoints,
        timeline,
        data,
        limits,
        setup,
        model_catalog,
        memory: test_memory(&deps),
        plan: test_plan(&deps),
        rules: test_rules(&deps),
        context: test_context(&deps, Arc::clone(&mailbox)),
        governor: Arc::clone(&governor),
        sessions: kas_server::testing::test_sessions(&deps, &agents, &mailbox, &governor).await,
        storage: kas_server::testing::test_storage_service(&deps, Arc::clone(&governor)).service,
        overlap: kas_app::OverlapService::new(deps.clone(), Arc::new(kas_app::NoopDeliverer)),
        preview: kas_app::PreviewService::new(
            deps.clone(),
            kas_app::PreviewPorts {
                listening: Arc::new(kas_app::testing::FakeListening::default()),
                procs: Arc::new(kas_app::testing::FakeProcesses::default()),
                roots: Arc::new(kas_app::testing::FakeAgentRoots::default()),
            },
            kas_app::Exclusions::new(None, []),
        ),
        notify: kas_server::testing::test_notify_service(&deps).await,
        templates: bind_templates,
        transfer: kas_server::testing::test_transfer_service(&deps).0,
        merge_queue,
        forge: bind_forge,
        reports: kas_server::testing::test_report_service(&deps, Arc::clone(&mailbox)),
        autonomy: Arc::clone(&bind_autonomy),
        secrets: bind_secrets,
        questions: kas_server::testing::test_question_service(
            &deps,
            Arc::clone(&mailbox),
            test_memory(&deps),
            test_rules(&deps),
            Arc::new(kas_app::testing::InMemoryFeedRepo::new())
                as Arc<dyn kas_app::ports::FeedRepo>,
        ),
        changesets: bind_changesets.changesets,
        onboarding: bind_changesets.onboarding,
        tooling: bind_tooling,
        usage: kas_server::testing::test_usage_service(
            &deps,
            &agents,
            Arc::new(kas_app::testing::InMemoryFeedRepo::new())
                as Arc<dyn kas_app::ports::FeedRepo>,
        ),
        stats: kas_server::testing::test_stats_service(&deps, &settings_service),
        reviewer: kas_server::testing::test_reviewer_service(
            &deps,
            Arc::clone(&mailbox),
            Arc::clone(&bind_autonomy),
        ),
        remote: kas_server::testing::RemoteOptions::default().service(&deps),
        folders: kas_server::testing::RemoteOptions::default().folders(),
        set_semantic_search: test_semantic_search(),
        get_semantic_search: test_get_semantic_search(),
        doctor: kas_server::testing::fake_doctor_runner(),
        identity: kas_server::DaemonIdentity::for_tests(),
        shutdown: kas_server::ShutdownHandle::new(),
    };
    let app = UiServer::new(
        deps,
        agents,
        mailbox,
        coordinator,
        settings_service,
        host,
        "test-token".into(),
    )
    .router();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = crate::common::spawn_router(listener, app);
    let mut ws = connect(&format!("ws://{addr}/ui")).await;
    send_client(
        &mut ws,
        &ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            token: "test-token".into(),
            client: "kas-daemon-test".into(),
        },
    )
    .await;
    expect_welcome(&mut ws).await;
    ws
}

fn test_rules(deps: &kas_app::Deps) -> Arc<kas_app::RulesService> {
    let fakes = kas_app::testing::MemoryFakes::new();
    Arc::new(
        kas_app::RulesService::new(
            deps.clone(),
            fakes.deps(),
            Arc::new(kas_app::testing::FakeRuleRepo::new(
                Arc::clone(&fakes.records) as Arc<dyn kas_app::ports::MemoryRepo>,
            )) as Arc<dyn kas_app::ports::RuleRepo>,
        )
        .with_plans(
            Arc::new(kas_app::testing::FakePlanRepo::new()) as Arc<dyn kas_app::ports::PlanRepo>
        ),
    )
}

fn test_plan(deps: &kas_app::Deps) -> Arc<kas_app::PlanService> {
    Arc::new(kas_app::PlanService::new(
        deps.clone(),
        Arc::new(kas_app::testing::FakePlanRepo::new()) as Arc<dyn kas_app::ports::PlanRepo>,
        kas_app::testing::MemoryFakes::new().records as Arc<dyn kas_app::ports::MemoryRepo>,
    ))
}

fn test_context(
    deps: &kas_app::Deps,
    mailbox: Arc<kas_app::MailboxService>,
) -> Arc<kas_app::services::ContextService> {
    Arc::new(
        kas_app::services::ContextService::new(deps.clone(), test_memory(deps))
            .with_mailbox(mailbox)
            .with_snapshots(Arc::new(kas_app::testing::FakeContextSnapshotRepo::new())
                as Arc<dyn kas_app::ports::ContextSnapshotRepo>),
    )
}

fn test_memory(deps: &kas_app::Deps) -> Arc<kas_app::services::MemoryService> {
    let fakes = kas_app::testing::MemoryFakes::new();
    fakes
        .embedder
        .set_status(kas_app::ports::EmbedderStatus::Disabled);
    Arc::new(kas_app::services::MemoryService::new(
        deps.clone(),
        fakes.deps(),
    ))
}

fn test_semantic_status(enabled: bool) -> kas_app::SemanticSearchStatus {
    kas_app::SemanticSearchStatus {
        enabled,
        embedder: if enabled {
            kas_app::ports::EmbedderStatus::Ready
        } else {
            kas_app::ports::EmbedderStatus::Disabled
        },
        model: kas_app::SemanticModelInfo {
            name: "EmbeddingGemma 300M".into(),
            download_bytes: 1_256_483_589,
            location: std::env::temp_dir()
                .join("kas-models")
                .to_string_lossy()
                .into_owned(),
            disk_free_bytes: 1,
        },
    }
}

fn test_semantic_search() -> kas_server::SetSemanticSearch {
    Arc::new(|enabled| Box::pin(async move { Ok(test_semantic_status(enabled)) }))
}

fn test_get_semantic_search() -> kas_server::GetSemanticSearch {
    Arc::new(|| Box::pin(async { Ok(test_semantic_status(false)) }))
}

pub(crate) async fn spawn_claude(ws: &mut WsStream) {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    send_request(
        ws,
        RequestId(3),
        Command::CreateProject {
            name: "Demo".into(),
            path: git.path().to_string_lossy().into_owned(),
            description: None,
            icon: None,
        },
    )
    .await;
    let project = expect_project_response(ws, RequestId(3)).await;
    send_request(
        ws,
        RequestId(4),
        Command::SpawnAgent {
            project,
            agent: kas_server::testing::sample_new_agent(),
        },
    )
    .await;
    expect_agent_response(ws, RequestId(4)).await;
}
