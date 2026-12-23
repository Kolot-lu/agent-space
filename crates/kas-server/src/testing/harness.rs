//! Live `/ui` WebSocket harness for integration tests.

use super::harness_remote::RemoteOptions;
use super::harness_state::{PreviewFakes, UiHarness};
use super::semantic::{test_semantic_status, test_semantic_switch};
use super::{
    TestCommands, TestStorage, fake_doctor_runner, test_agent_service, test_command_service,
    test_storage_service,
};
use crate::{DaemonIdentity, MemoryService, ShutdownHandle, UiServer};
use kas_app::ports::EmbedderStatus;
use kas_app::ports::{MemoryRepo, PlanRepo, RuleRepo};
use kas_app::testing::{
    FakeBackupStore, FakeConnector, FakeModelCatalogRepo, FakeModelDiscovery, FakePlanRepo,
    FakeRuleRepo, FakeSettingsRepo, FakeWorkspace, InMemorySecretStore, MemoryFakes,
    ScriptedProviderSetup, fake_context_service, memory_deps, utc_limit_service,
};
use kas_app::{
    BroadcastEventBus, DataService, EventBus, ModelCatalogService, ProviderSetupService,
    SecretStore, SettingsRepo,
};
use kas_app::{PlanService, RulesService};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;

/// Spawns a [`UiServer`] on a random localhost port with the given connector and token.
///
/// # Panics
/// Panics when binding or serving fails.
pub async fn serve_ui(token: &str, connector: Arc<FakeConnector>) -> UiHarness {
    serve_ui_with(token, connector, RemoteOptions::default()).await
}

/// Like [`serve_ui`], with a chosen daemon crypto and an optional spoofed peer address.
///
/// # Panics
/// Panics when binding or serving fails.
pub async fn serve_ui_with(
    token: &str,
    connector: Arc<FakeConnector>,
    remote_options: RemoteOptions,
) -> UiHarness {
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
    let preview_fakes = PreviewFakes::default();
    let preview = kas_app::PreviewService::new(
        deps.clone(),
        kas_app::PreviewPorts {
            listening: Arc::clone(&preview_fakes.listening) as _,
            procs: Arc::clone(&preview_fakes.procs) as _,
            roots: Arc::clone(&preview_fakes.roots) as _,
        },
        kas_app::Exclusions::new(None, []),
    );
    preview.attach_screenshots(kas_app::ScreenshotPorts {
        repo: Arc::clone(&preview_fakes.repo) as _,
        taker: Arc::clone(&preview_fakes.taker) as _,
        device_name: "test-device".into(),
    });
    let notify = super::test_notify_service(&deps).await;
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
    let autonomy = super::test_autonomy_service(&deps, Arc::clone(&feed));
    reports.bind_autonomy(Arc::clone(&autonomy));
    let usage = super::test_usage_service(&deps, &agents, feed);
    reports.bind_usage(Arc::clone(&usage));
    let stats = super::test_stats_service(&deps, &settings);
    let review = review.with_autonomy(Arc::clone(&autonomy));
    let (merge_queue, merge_entries) = super::merge_queue::test_merge_queue(
        &deps,
        Arc::clone(&commands),
        Arc::clone(&mailbox),
        &review,
    );
    let setup_probe = Arc::new(ScriptedProviderSetup::new());
    let settings_repo = Arc::new(FakeSettingsRepo::new());
    let data = DataService::new(
        Arc::new(FakeBackupStore::new(workspace_root.clone())),
        Arc::clone(&settings_repo) as Arc<dyn SettingsRepo>,
        Arc::clone(&deps.projects),
        Arc::clone(&deps.agents),
        9,
    );
    let archive = Arc::new(super::FakeArchive::default());
    data.attach_archive(archive.deps(
        Arc::new(kas_app::testing::FakeSecretRepo::new()),
        Arc::new(kas_app::testing::FakeFolderScanner::new()),
        Arc::clone(&deps.bus),
    ));
    let secrets = Arc::new(InMemorySecretStore::new());
    let (secrets_service, secret_files) =
        super::test_secrets_service(&deps, Arc::clone(&secrets) as Arc<dyn SecretStore>);
    let (forge, forge_client, forge_links) =
        super::test_forge(&deps, Arc::clone(&secrets_service), &review);
    let memory_fakes = MemoryFakes::new();
    memory_fakes.embedder.set_status(EmbedderStatus::Disabled);
    let semantic_settings = workspace_root.join("memory").join("settings.json");
    let memory = Arc::new(MemoryService::new(deps.clone(), memory_fakes.deps()));
    let plans = Arc::new(FakePlanRepo::new());
    let plan = Arc::new(PlanService::new(
        deps.clone(),
        Arc::clone(&plans) as Arc<dyn PlanRepo>,
        Arc::clone(&memory_fakes.records) as Arc<dyn kas_app::ports::MemoryRepo>,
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
    let tooling_repo = Arc::new(kas_app::testing::FakeToolingRepo::new());
    let tooling = Arc::new(kas_app::testing::tooling_on_fakes(
        deps.clone(),
        Arc::clone(&tooling_repo) as Arc<dyn kas_app::ports::ToolingRepo>,
        Arc::clone(&memory_fakes.files) as Arc<dyn kas_app::ports::RepoFiles>,
        Arc::clone(&secrets_service),
    ));
    let wired = super::test_changeset_services(super::TestChangesetDeps {
        deps: deps.clone(),
        agents: Arc::clone(&agents),
        mailbox: Arc::clone(&mailbox),
        settings: Arc::clone(&settings),
        memory: Arc::clone(&memory),
        rules: Arc::clone(&rules),
        secrets: Arc::clone(&secrets_service),
        autonomy: Arc::clone(&autonomy),
        files: Arc::clone(&memory_fakes.files),
        tooling: Arc::clone(&tooling),
    });
    let (templates, template_cloner) = super::test_template_service(super::TestTemplateDeps {
        deps: deps.clone(),
        tooling: tooling_repo as Arc<dyn kas_app::ports::ToolingRepo>,
        rules: Arc::clone(&rules),
        settings: Arc::clone(&settings),
        autonomy: Arc::clone(&autonomy),
        secrets: Arc::clone(&secrets_service),
        changesets: Arc::clone(&wired.changesets),
    });
    let (transfer, transfer_files) = super::test_transfer_service(&deps);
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
    let update = super::update::test_update_service(&agents, &data);
    let remote = remote_options.service(&deps);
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
            sessions: super::test_sessions(&deps, &agents, &mailbox, &governor).await,
            storage: Arc::clone(&storage),
            overlap,
            preview: Arc::clone(&preview),
            notify,
            templates: Arc::clone(&templates),
            transfer: Arc::clone(&transfer),
            merge_queue,
            forge,
            reports: Arc::clone(&reports),
            autonomy: Arc::clone(&autonomy),
            secrets: Arc::clone(&secrets_service),
            questions: Arc::clone(&questions),
            changesets: Arc::clone(&wired.changesets),
            onboarding: Arc::clone(&wired.onboarding),
            tooling,
            usage,
            stats,
            reviewer: super::test_reviewer_service(
                &deps,
                Arc::clone(&mailbox),
                Arc::clone(&autonomy),
            ),
            remote: Arc::clone(&remote),
            update: Arc::clone(&update.service),
            folders: remote_options.folders(),
            set_semantic_search,
            get_semantic_search,
            doctor: fake_doctor_runner(),
            identity: DaemonIdentity::for_tests(),
            shutdown: shutdown.clone(),
        },
        token.to_owned(),
    )
    .router();
    let app = remote_options.spoof_peer(app);
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let shutdown_wait = shutdown.clone();
    tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async move {
            shutdown_wait.wait().await;
        })
        .await
        .expect("serve");
    });
    UiHarness {
        preview,
        preview_fakes,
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
        changesets: wired.changesets,
        onboarding: wired.onboarding,
        repo_detector: wired.detector,
        secret_files,
        semantic_settings,
        shutdown,
        merge_entries,
        forge_client,
        forge_links,
        archive,
        remote,
        update,
        templates,
        template_cloner,
        transfer_files,
    }
}
