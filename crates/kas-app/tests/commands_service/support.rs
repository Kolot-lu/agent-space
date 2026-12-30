//! Shared fixture and helpers for [`CommandService`] tests.

use kas_app::ports::{CommandRunner, ProgressParsers, SystemLoad, SystemMonitor};
use kas_app::testing::{
    FakeCommandRunner, FakeOutputBytesRepo, FakeProcessScript, FakeProgressParsers,
    FakeRunLogStore, FakeSettingsRepo, FakeSystemMonitor, FixedClock, InMemoryCommandHistory,
    InMemoryCommandJournal, RecordingDeliverer, RecordingEventBus, RejectingConnector,
    RejectingWorkspace, SequentialIdGen, manual_governor, memory_deps, sample_model,
    write_bare_git_dir,
};
use kas_app::{
    CommandDeps, CommandLimits, CommandService, NewProject, ProjectScope, ProjectService,
    RunCommandRequest,
};
use kas_domain::{
    Agent, AgentCommand, AgentId, AgentKind, AgentName, AgentWorkspace, CommandClass, CommandId,
    CommandRun, CommandStatus, PermissionMode, ProjectIcon, ProjectId, ProjectName, RoleName,
    WaitMode,
};
use std::sync::Arc;
use std::time::Duration;
use time::OffsetDateTime;

pub(crate) struct Fixture {
    pub(crate) command_deps: CommandDeps,
    pub(crate) journal: Arc<InMemoryCommandJournal>,
    pub(crate) history: Arc<InMemoryCommandHistory>,
    pub(crate) service: Arc<CommandService>,
    pub(crate) governor: Arc<kas_app::ResourceGovernor>,
    pub(crate) runner: Arc<FakeCommandRunner>,
    pub(crate) monitor: Arc<FakeSystemMonitor>,
    pub(crate) deliverer: Arc<RecordingDeliverer>,
    pub(crate) bus: Arc<RecordingEventBus>,
    pub(crate) clock: Arc<FixedClock>,
    pub(crate) settings: Arc<FakeSettingsRepo>,
    pub(crate) run_logs: Arc<FakeRunLogStore>,
    pub(crate) output_bytes: Arc<FakeOutputBytesRepo>,
    pub(crate) deps: kas_app::Deps,
    pub(crate) root: tempfile::TempDir,
    pub(crate) project_id: kas_domain::ProjectId,
}

pub(crate) fn healthy_load() -> SystemLoad {
    FakeSystemMonitor::admitting_load()
}

pub(crate) fn low_ram_load() -> SystemLoad {
    SystemLoad {
        ram_used_percent: 90,
        ram_total_bytes: 16 << 30,
        ram_available_bytes: 1 << 30,
        swap_used_percent: 0,
        cpu_percent: 20,
        sampled_at: OffsetDateTime::UNIX_EPOCH,
    }
}

pub(crate) async fn fixture() -> Fixture {
    fixture_with_limits(CommandLimits::default()).await
}

/// A fixture where only one heavy command runs at a time.
pub(crate) async fn fixture_heavy_cap_one() -> Fixture {
    fixture_with_limits(CommandLimits {
        heavy_cap: 1,
        ..CommandLimits::default()
    })
    .await
}

/// [`fixture_heavy_cap_one`] plus a second project and `scripts` long-running scripts.
pub(crate) async fn two_project_fixture(scripts: u32) -> (Fixture, ProjectId, tempfile::TempDir) {
    let fx = fixture_heavy_cap_one().await;
    let (project_b, root_b) = extra_project(&fx, "other").await;
    for pid in 1..=scripts {
        fx.runner.push_script(long_script(pid));
    }
    (fx, project_b, root_b)
}

pub(crate) async fn fixture_with_limits(limits: CommandLimits) -> Fixture {
    let root = tempfile::tempdir().unwrap();
    write_bare_git_dir(root.path(), "main");
    let bus = Arc::new(RecordingEventBus::new());
    let clock = Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH));
    let ids = Arc::new(SequentialIdGen::new());
    let mut deps = memory_deps(
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        Arc::new(RejectingConnector),
        Arc::new(RejectingWorkspace),
    );
    deps.clock = Arc::clone(&clock) as Arc<dyn kas_app::Clock>;
    deps.ids = Arc::clone(&ids) as Arc<dyn kas_app::IdGen>;
    let projects = ProjectService::new(deps.clone());
    let project = projects
        .create(NewProject {
            name: ProjectName::new("demo").unwrap(),
            root: root.path().to_path_buf(),
            description: None,
            icon: ProjectIcon::Monogram,
        })
        .await
        .unwrap();
    let runner = Arc::new(FakeCommandRunner::new());
    let monitor = Arc::new(FakeSystemMonitor::new());
    monitor.set_load(healthy_load());
    let deliverer = Arc::new(RecordingDeliverer::new());
    let settings = Arc::new(FakeSettingsRepo::new());
    let run_logs = Arc::new(FakeRunLogStore::new());
    let output_bytes = Arc::new(FakeOutputBytesRepo::new());
    let journal = Arc::new(InMemoryCommandJournal::new());
    let history = Arc::new(InMemoryCommandHistory::default());
    let cmd_deps = CommandDeps {
        runner: Arc::clone(&runner) as Arc<dyn CommandRunner>,
        monitor: Arc::clone(&monitor) as Arc<dyn SystemMonitor>,
        parsers: Arc::new(FakeProgressParsers::new()) as Arc<dyn ProgressParsers>,
        clock: Arc::clone(&clock) as Arc<dyn kas_app::Clock>,
        ids: Arc::clone(&ids) as Arc<dyn kas_app::IdGen>,
        bus: Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        deliverer: Arc::clone(&deliverer) as Arc<dyn kas_app::MessageDeliverer>,
        agents: Arc::clone(&deps.agents),
        projects: Arc::clone(&deps.projects),
        settings: Arc::clone(&settings) as Arc<dyn kas_app::SettingsRepo>,
        storage: None,
        run_logs: Some(Arc::clone(&run_logs) as Arc<dyn kas_app::RunLogStore>),
        output_bytes: Some(Arc::clone(&output_bytes) as Arc<dyn kas_app::ports::OutputBytesRepo>),
        journal: Some(Arc::clone(&journal) as Arc<dyn kas_app::CommandJournalRepo>),
        history: Some(Arc::clone(&history) as Arc<dyn kas_app::CommandHistoryRepo>),
    };
    let governor = manual_governor(
        Arc::clone(&settings) as Arc<dyn kas_app::SettingsRepo>,
        limits,
    );
    let service = CommandService::new(cmd_deps.clone(), Arc::clone(&governor));
    Fixture {
        command_deps: cmd_deps,
        journal,
        history,
        service,
        governor,
        runner,
        monitor,
        deliverer,
        bus,
        clock,
        settings,
        run_logs,
        output_bytes,
        deps,
        root,
        project_id: project.id(),
    }
}

/// The service of the next daemon: same stores, nothing in memory.
pub(crate) fn restarted(fx: &Fixture) -> Arc<CommandService> {
    let settings = Arc::clone(&fx.settings) as Arc<dyn kas_app::SettingsRepo>;
    CommandService::new(
        fx.command_deps.clone(),
        manual_governor(settings, CommandLimits::default()),
    )
}

pub(crate) async fn seed_idle_agent(fx: &Fixture, name: &str) -> Agent {
    seed_agent(fx, name, "core", AgentKind::Worker).await
}

pub(crate) async fn seed_coordinator(fx: &Fixture) -> Agent {
    seed_agent(fx, "coordinator", "coordinator", AgentKind::Coordinator).await
}

pub(crate) async fn seed_agent(fx: &Fixture, name: &str, role: &str, kind: AgentKind) -> Agent {
    let id = AgentId::from_uuid(fx.deps.ids.next_uuid());
    let mut agent = Agent::new(
        id,
        fx.project_id,
        AgentName::new(name).unwrap(),
        RoleName::new(role).unwrap(),
        kind,
        sample_model(),
        PermissionMode::Manual,
    );
    agent.apply(AgentCommand::Start).unwrap();
    agent.apply(AgentCommand::SessionReady).unwrap();
    agent.set_workspace(AgentWorkspace::InPlace {
        cwd: fx.root.path().to_path_buf(),
    });
    fx.deps.agents.save(&agent).await.unwrap();
    agent
}

pub(crate) fn long_script(pid: u32) -> FakeProcessScript {
    FakeProcessScript::hanging(pid)
}

pub(crate) fn quick_script(lines: Vec<&str>, code: i32) -> FakeProcessScript {
    FakeProcessScript {
        lines: lines.into_iter().map(str::to_owned).collect(),
        exit_code: code,
        delay: None,
        rss_bytes: Some(512),
        pid: Some(1),
    }
}

pub(crate) fn heavy_req(fx: &Fixture, agent: Option<AgentId>, wait: WaitMode) -> RunCommandRequest {
    heavy_req_for(fx.project_id, agent, wait)
}

pub(crate) fn heavy_req_for(
    project: ProjectId,
    agent: Option<AgentId>,
    wait: WaitMode,
) -> RunCommandRequest {
    RunCommandRequest {
        project,
        agent,
        argv: vec!["cargo".into(), "test".into()],
        cwd: None,
        class: Some(CommandClass::Test),
        wait,
        env: Vec::new(),
        secrets: kas_app::ResolvedSecrets::empty(),
        task: None,
        description: None,
    }
}

pub(crate) async fn extra_project(fx: &Fixture, name: &str) -> (ProjectId, tempfile::TempDir) {
    let root = tempfile::tempdir().unwrap();
    write_bare_git_dir(root.path(), "main");
    let projects = ProjectService::new(fx.deps.clone());
    let project = projects
        .create(NewProject {
            name: ProjectName::new(name).unwrap(),
            root: root.path().to_path_buf(),
            description: None,
            icon: ProjectIcon::Monogram,
        })
        .await
        .unwrap();
    (project.id(), root)
}

pub(crate) fn other_req(fx: &Fixture, argv: Vec<String>) -> RunCommandRequest {
    RunCommandRequest {
        project: fx.project_id,
        agent: None,
        argv,
        cwd: None,
        class: Some(CommandClass::Other),
        wait: WaitMode::Detached,
        env: Vec::new(),
        secrets: kas_app::ResolvedSecrets::empty(),
        task: None,
        description: None,
    }
}

pub(crate) async fn run_heavy(fx: &Fixture, agent: Option<AgentId>, wait: WaitMode) -> CommandRun {
    fx.service.run(heavy_req(fx, agent, wait)).await.unwrap()
}

pub(crate) async fn run_heavy_for(fx: &Fixture, project: ProjectId) -> CommandRun {
    fx.service
        .run(heavy_req_for(project, None, WaitMode::Detached))
        .await
        .unwrap()
}

/// Upper limit of every wait in this suite. A passing test never gets near it, and a busy
/// computer must not fail one.
const PATIENCE: Duration = Duration::from_mins(1);

/// Polls `check` until it returns `Ok`. A wait that gives up says what it saw last.
pub(crate) async fn eventually<T, S: std::fmt::Debug>(
    what: &str,
    mut check: impl AsyncFnMut() -> Result<T, S>,
) -> T {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let seen = match check().await {
            Ok(found) => return found,
            Err(seen) => seen,
        };
        assert!(
            tokio::time::Instant::now() <= deadline,
            "timed out waiting for {what}, last={seen:?}"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

pub(crate) async fn await_status(
    service: &CommandService,
    id: CommandId,
    pred: impl Fn(&CommandStatus) -> bool,
) -> CommandRun {
    eventually("a command status", async || {
        let run = service.get(ProjectScope::Owner, id).unwrap();
        if pred(run.status()) {
            Ok(run)
        } else {
            Err(run.status().clone())
        }
    })
    .await
}

pub(crate) async fn await_deliveries(fx: &Fixture, count: usize) {
    eventually("deliveries", async || {
        let recorded = fx.deliverer.recorded();
        if recorded.len() >= count {
            Ok(())
        } else {
            Err(recorded)
        }
    })
    .await;
}

/// Secrets service over in-memory ports, sharing the fixture's deps.
pub(crate) fn secrets_with(
    fx: &Fixture,
) -> (
    kas_app::SecretsService,
    Arc<kas_app::testing::FakeSecretRepo>,
    Arc<kas_app::testing::InMemorySecretStore>,
) {
    let repo = Arc::new(kas_app::testing::FakeSecretRepo::new());
    let store = Arc::new(kas_app::testing::InMemorySecretStore::new());
    let secrets = kas_app::SecretsService::new(
        fx.deps.clone(),
        Arc::clone(&repo) as Arc<dyn kas_app::SecretRepo>,
        Arc::clone(&store) as Arc<dyn kas_app::ports::SecretStore>,
    );
    (secrets, repo, store)
}
