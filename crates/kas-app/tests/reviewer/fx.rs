//! Shared in-memory graph for reviewer service tests.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::ports::{FeedRepo, ReportRepo, ReviewRepo, UsageRepo};
use kas_app::testing::{
    FakeConnector, FakeReviewRepo, FakeUsageRepo, FakeWorkspace, InMemoryAutonomyRepo,
    InMemoryFeedRepo, InMemoryReportRepo, RecordingDeliverer, RecordingEventBus, allowed_connector,
    assign_and_start, create_titled_task, memory_and_rules, memory_deps_with_mcp,
    monogram_new_project, sample_model, write_bare_git_dir,
};
use kas_app::{
    AgentService, AutonomyService, CheckpointService, CompleteArgs, Deps, MailboxService,
    MessageDeliverer, ProjectService, ReportService, ReviewService, ReviewerService, SettingsRepo,
    TaskService, UsageService,
};
use kas_domain::{
    AgentId, AgentKind, AgentName, PermissionMode, ProjectId, ReviewerPolicy, RoleName, TaskId,
};
use std::sync::Arc;

pub(crate) struct Fx {
    pub deps: Deps,
    pub connector: Arc<FakeConnector>,
    pub agents: Arc<AgentService>,
    pub mailbox: Arc<MailboxService>,
    pub reports: Arc<ReportService>,
    pub review: Arc<ReviewService>,
    pub reviewer: Arc<ReviewerService>,
    pub tasks: TaskService,
    pub usage: Arc<UsageService>,
    pub usage_repo: Arc<FakeUsageRepo>,
    pub setup: Arc<kas_app::testing::ScriptedProviderSetup>,
    pub settings: Arc<kas_app::testing::FakeSettingsRepo>,
    pub project: ProjectId,
    pub worker: AgentId,
    pub coordinator: AgentId,
    pub _git: tempfile::TempDir,
}

pub(crate) async fn fixture() -> Fx {
    let connector = allowed_connector();
    connector
        .allow_model("fake", "fake-model", &[], true)
        .expect("fake model");
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    let bus = Arc::new(RecordingEventBus::new());
    let mcp = Arc::new(kas_app::testing::FakeMcpAccess::new());
    let workspace = Arc::new(FakeWorkspace::new(
        std::env::temp_dir().join("kas-app-reviewer-wt"),
    ));
    let deps = memory_deps_with_mcp(
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        workspace as Arc<dyn kas_app::ports::Workspace>,
        mcp as Arc<dyn kas_app::ports::McpAccess>,
    );
    let project = ProjectService::new(deps.clone())
        .create(monogram_new_project("Reviewer", git.path().to_path_buf()))
        .await
        .expect("project");
    let (agents, mailbox) = kas_app::build_agent_graph(deps.clone());
    let coordinator = spawn_named(
        &agents,
        project.id(),
        "lead",
        "lead",
        AgentKind::Coordinator,
    )
    .await;
    let worker = spawn_named(&agents, project.id(), "hand", "core", AgentKind::Worker).await;
    let feed = Arc::new(InMemoryFeedRepo::new());
    let autonomy = AutonomyService::new(
        deps.clone(),
        Arc::new(InMemoryAutonomyRepo::new()) as Arc<dyn kas_app::AutonomyRepo>,
        Arc::clone(&feed) as Arc<dyn FeedRepo>,
        Arc::new(RecordingDeliverer::new()) as Arc<dyn MessageDeliverer>,
    );
    let tasks = TaskService::new(deps.clone());
    let reports = Arc::new(ReportService::new(
        deps.clone(),
        Arc::new(InMemoryReportRepo::new()) as Arc<dyn ReportRepo>,
        Arc::clone(&feed) as Arc<dyn FeedRepo>,
        Arc::clone(&mailbox),
        tasks.clone(),
    ));
    reports.bind_autonomy(Arc::clone(&autonomy));
    let checkpoints =
        CheckpointService::new(deps.clone(), Arc::clone(&agents), Arc::clone(&mailbox));
    let review = ReviewService::new(deps.clone(), Arc::clone(&mailbox))
        .with_checkpoints(Arc::clone(&checkpoints))
        .with_autonomy(Arc::clone(&autonomy));
    let (_, rules, _) = memory_and_rules(&deps);
    let reviewer = ReviewerService::new(
        deps.clone(),
        Arc::new(FakeReviewRepo::new()) as Arc<dyn ReviewRepo>,
        Arc::clone(&feed) as Arc<dyn FeedRepo>,
        Arc::clone(&mailbox),
        Arc::clone(&autonomy),
    );
    reports.bind_reviewer(Arc::clone(&reviewer));
    review.bind_reviewer(Arc::clone(&reviewer));
    tasks.bind_reviewer(Arc::clone(&reviewer));
    let (catalog, setup, settings) = catalog(&connector, &bus);
    reviewer.bind(
        Arc::clone(&agents),
        Arc::clone(&review),
        catalog,
        Arc::clone(&rules),
        checkpoints,
    );
    let usage_repo = Arc::new(FakeUsageRepo::with_tasks(Arc::clone(&deps.tasks)));
    let usage = UsageService::new(
        deps.clone(),
        Arc::clone(&usage_repo) as Arc<dyn UsageRepo>,
        Arc::clone(&feed) as Arc<dyn FeedRepo>,
        time::UtcOffset::UTC,
    );
    usage.bind_agents(&agents);
    agents.bind_usage(Arc::clone(&usage));
    reviewer.bind_usage(Arc::clone(&usage));
    let fx = Fx {
        deps,
        connector,
        agents,
        mailbox,
        reports,
        review,
        reviewer,
        tasks,
        usage,
        usage_repo,
        setup,
        settings,
        project: project.id(),
        worker,
        coordinator,
        _git: git,
    };
    mark_ready(&fx, &["claude", "fake"]).await;
    fx
}

fn catalog(
    connector: &Arc<FakeConnector>,
    bus: &Arc<RecordingEventBus>,
) -> (
    Arc<kas_app::ModelCatalogService>,
    Arc<kas_app::testing::ScriptedProviderSetup>,
    Arc<kas_app::testing::FakeSettingsRepo>,
) {
    use kas_app::testing::{
        FakeArtifactFetcher, FakeInstallPlanner, FakeModelCatalogRepo, FakeModelDiscovery,
        FakeSettingsRepo, FixedClock, InMemorySecretStore, ScriptedProviderSetup,
    };
    use kas_app::{
        Clock, ModelCatalogRepo, ModelDiscovery, ProviderInstallPorts, ProviderSetup,
        ProviderSetupService, SecretStore, SettingsRepo,
    };
    let clock = Arc::new(FixedClock::new(time::OffsetDateTime::UNIX_EPOCH)) as Arc<dyn Clock>;
    let events = Arc::clone(bus) as Arc<dyn kas_app::EventBus>;
    let agents = Arc::clone(connector) as Arc<dyn kas_app::AgentConnector>;
    let scripted = Arc::new(ScriptedProviderSetup::new());
    let settings = Arc::new(FakeSettingsRepo::new());
    let setup = ProviderSetupService::new(
        Arc::clone(&agents),
        Arc::clone(&scripted) as Arc<dyn ProviderSetup>,
        Arc::new(InMemorySecretStore::new()) as Arc<dyn SecretStore>,
        Arc::clone(&settings) as Arc<dyn SettingsRepo>,
        Arc::clone(&events),
        ProviderInstallPorts {
            fetcher: Arc::new(FakeArtifactFetcher::new()),
            planner: Arc::new(FakeInstallPlanner::new()),
            providers_root: std::env::temp_dir().join("kas-reviewer-catalog"),
        },
    );
    (
        Arc::new(kas_app::ModelCatalogService::new(
            agents,
            Arc::new(FakeModelCatalogRepo::new()) as Arc<dyn ModelCatalogRepo>,
            Arc::new(FakeModelDiscovery::new()) as Arc<dyn ModelDiscovery>,
            Arc::new(setup),
            clock,
            events,
        )),
        scripted,
        settings,
    )
}

pub(crate) async fn mark_ready(fx: &Fx, providers: &[&str]) {
    let path = std::path::PathBuf::from("/opt/kas/cli");
    fx.setup
        .set_found(vec![(path.clone(), kas_app::BinarySource::UserInstall)]);
    fx.setup.set_logged_in(
        true,
        Some(kas_app::AccountLabel {
            email: Some("dev@example.test".into()),
            plan: None,
        }),
    );
    for provider in providers {
        let id = kas_domain::ProviderId::new(*provider).expect("provider");
        fx.settings
            .save_provider_binary(&id, &path)
            .await
            .expect("binary");
    }
}

pub(crate) async fn enable(fx: &Fx) {
    fx.reviewer
        .set_policy(fx.project, ReviewerPolicy::new(true, None))
        .await
        .expect("enable");
}

pub(crate) async fn started_task(fx: &Fx, title: &str) -> TaskId {
    started_for(fx, fx.worker, title).await
}

pub(crate) async fn started_for(fx: &Fx, worker: AgentId, title: &str) -> TaskId {
    let created = create_titled_task(&fx.tasks, fx.project, title).await;
    assign_and_start(&fx.tasks, created, worker).await.id()
}

pub(crate) async fn spawn_worker(fx: &Fx, name: &str) -> AgentId {
    spawn_named(&fx.agents, fx.project, name, "core", AgentKind::Worker).await
}

async fn spawn_named(
    agents: &AgentService,
    project: ProjectId,
    name: &str,
    role: &str,
    kind: AgentKind,
) -> AgentId {
    agents
        .spawn(
            project,
            AgentName::new(name).expect("name"),
            RoleName::new(role).expect("role"),
            kind,
            sample_model(),
            PermissionMode::Manual,
        )
        .await
        .expect("agent")
        .id()
}

pub(crate) fn complete_args() -> CompleteArgs {
    CompleteArgs {
        task: None,
        summary: "done".into(),
        files_changed: vec!["src/lib.rs".into()],
        learnings: Vec::new(),
        blockers: None,
    }
}

pub(crate) async fn complete(fx: &Fx) -> TaskId {
    let task = started_task(fx, "review me").await;
    fx.reports
        .complete_task(fx.worker, complete_args())
        .await
        .expect("complete");
    task
}

pub(crate) async fn finish_turn(fx: &Fx, agent: AgentId) {
    if let Some(session) = fx.connector.session(agent) {
        session.emit_turn_finished().await;
    }
}

pub(crate) fn reviewer_id(record: &kas_domain::TaskReviewRecord) -> AgentId {
    match record.state() {
        kas_domain::ReviewState::Running { reviewer } => *reviewer,
        other => panic!("expected running, got {other:?}"),
    }
}

pub(crate) async fn wait_running(fx: &Fx, task: TaskId) -> kas_domain::TaskReviewRecord {
    for _ in 0..40 {
        if let Some(record) = fx.reviewer.latest_for_task(task).await.expect("latest")
            && matches!(record.state(), kas_domain::ReviewState::Running { .. })
        {
            return record;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("review did not start");
}
