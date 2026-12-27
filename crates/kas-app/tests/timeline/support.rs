//! Shared fakes and helpers for timeline tests.

use kas_app::ProjectScope;
use kas_app::ports::{CommandRunner, ProgressParsers, SystemMonitor};
use kas_app::testing::{
    FakeCommandRunner, FakeProgressParsers, FakeSettingsRepo, FakeSystemMonitor, FakeWorkspace,
    FixedClock, RecordingEventBus, RejectingConnector, SequentialIdGen, manual_governor,
    memory_deps, sample_model, write_bare_git_dir,
};
use kas_app::{
    Checkpoint, Clock, CommandDeps, CommandLimits, CommandService, Deps, MailboxService,
    NewProject, NoopDeliverer, ProjectService, ReviewService, TaskService, TimelineService,
};
use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, AgentWorkspace, PermissionMode, ProjectIcon, ProjectName,
    RoleName, Task, TaskCommand, TaskId, TaskSpec, TaskTitle,
};
use std::sync::Arc;
use std::time::Duration;
use time::OffsetDateTime;

pub(crate) struct Fixture {
    pub(crate) timeline: Arc<TimelineService>,
    pub(crate) tasks: TaskService,
    pub(crate) review: Arc<ReviewService>,
    pub(crate) mailbox: Arc<MailboxService>,
    pub(crate) commands: Arc<CommandService>,
    pub(crate) runner: Arc<FakeCommandRunner>,
    pub(crate) workspace: Arc<FakeWorkspace>,
    pub(crate) deps: Deps,
    pub(crate) project: kas_domain::ProjectId,
    pub(crate) clock: Arc<FixedClock>,
    pub(crate) root: tempfile::TempDir,
}

pub(crate) async fn fixture() -> Fixture {
    let root = tempfile::tempdir().expect("temp");
    write_bare_git_dir(root.path(), "main");
    let bus = Arc::new(RecordingEventBus::new());
    let clock = Arc::new(FixedClock::new(
        OffsetDateTime::UNIX_EPOCH + time::Duration::hours(12),
    ));
    let workspace = Arc::new(FakeWorkspace::new(root.path().join("trees")));
    let mut deps = memory_deps(
        bus.clone() as Arc<dyn kas_app::EventBus>,
        Arc::new(RejectingConnector),
        workspace.clone() as Arc<dyn kas_app::Workspace>,
    );
    deps.ids = Arc::new(SequentialIdGen::new());
    deps.clock = clock.clone();
    let created = ProjectService::new(deps.clone())
        .create(NewProject {
            name: ProjectName::new("axis").expect("name"),
            root: root.path().to_path_buf(),
            description: None,
            icon: ProjectIcon::Monogram,
        })
        .await
        .expect("project");
    let mailbox = MailboxService::new(deps.clone(), Arc::new(NoopDeliverer));
    let mailbox = Arc::new(mailbox);
    let runner = Arc::new(FakeCommandRunner::new());
    let commands = open_commands(&deps, &clock, runner.clone());
    Fixture {
        timeline: TimelineService::new(deps.clone(), commands.clone()),
        tasks: TaskService::new(deps.clone()),
        review: ReviewService::new(deps.clone(), mailbox.clone()),
        mailbox,
        commands,
        runner,
        workspace,
        project: created.id(),
        deps,
        clock,
        root,
    }
}

fn open_commands(
    deps: &Deps,
    clock: &Arc<FixedClock>,
    runner: Arc<FakeCommandRunner>,
) -> Arc<CommandService> {
    let settings = Arc::new(FakeSettingsRepo::new());
    let monitor = Arc::new(FakeSystemMonitor::new());
    monitor.set_admitting_load();
    let limits = CommandLimits::default();
    let governor = manual_governor(settings.clone(), limits);
    CommandService::new(
        CommandDeps {
            runner: runner as Arc<dyn CommandRunner>,
            monitor: monitor as Arc<dyn SystemMonitor>,
            parsers: Arc::new(FakeProgressParsers::new()) as Arc<dyn ProgressParsers>,
            clock: clock.clone() as Arc<dyn Clock>,
            ids: deps.ids.clone(),
            bus: deps.bus.clone(),
            deliverer: Arc::new(NoopDeliverer),
            agents: deps.agents.clone(),
            projects: deps.projects.clone(),
            settings: settings as Arc<dyn kas_app::SettingsRepo>,
            storage: None,
            run_logs: None,
            output_bytes: None,
            journal: None,
            history: None,
        },
        governor,
    )
}

pub(crate) async fn seed_worker(fx: &Fixture, project: kas_domain::ProjectId, name: &str) -> Agent {
    let project_row = fx
        .deps
        .projects
        .get(project)
        .await
        .expect("get")
        .expect("row");
    let repo = project_row.repos()[0].id();
    let id = AgentId::from_uuid(fx.deps.ids.next_uuid());
    let mut agent = Agent::new(
        id,
        project,
        AgentName::new(name).expect("agent"),
        RoleName::new("core").expect("role"),
        AgentKind::Worker,
        sample_model(),
        PermissionMode::Manual,
    );
    let cwd = fx.root.path().to_path_buf();
    agent.set_workspace(AgentWorkspace::Worktree {
        cwd,
        repo,
        others: Vec::new(),
        read_only: Vec::new(),
    });
    fx.deps.agents.save(&agent).await.expect("save");
    agent
}

pub(crate) async fn assign_owner(fx: &Fixture, task: TaskId, worker: AgentId) {
    fx.tasks
        .assign(ProjectScope::Owner, task, Some(worker))
        .await
        .unwrap();
}

pub(crate) async fn apply_owner(fx: &Fixture, task: TaskId, command: TaskCommand) -> Task {
    fx.tasks
        .apply(ProjectScope::Owner, task, command)
        .await
        .unwrap()
}

pub(crate) async fn new_task(fx: &Fixture, title: &str) -> Task {
    let title = TaskTitle::new(title).expect("title");
    let role = RoleName::new("core").expect("role");
    fx.tasks
        .create(fx.project, title, TaskSpec::default(), role)
        .await
        .expect("task")
}

pub(crate) async fn wait_finished(fx: &Fixture, id: kas_domain::CommandId) {
    let start = tokio::time::Instant::now();
    while !fx
        .commands
        .get(ProjectScope::Owner, id)
        .expect("run")
        .status()
        .is_finished()
    {
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "command still running"
        );
        tokio::time::sleep(Duration::from_millis(15)).await;
    }
}

pub(crate) fn checkpoint(number: u32, label: &str, created_at: i64) -> Checkpoint {
    let mut item = Checkpoint {
        number,
        label: String::new(),
        created_at,
        commit: String::new(),
        head: "head".into(),
        files: 2,
        added: 2,
        removed: 1,
    };
    label.clone_into(&mut item.label);
    item.commit = format!("sha-{number}");
    item
}
