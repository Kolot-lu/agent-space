//! Fixture for [`RuleGate`] tests.

#![allow(clippy::expect_used, clippy::unwrap_used, dead_code)]

use kas_app::ports::{
    CommandRunner, MemoryRepo, PlanRepo, ProgressParsers, RuleRepo, SystemMonitor,
};
use kas_app::testing::{
    FakeCommandRunner, FakePlanRepo, FakeProgressParsers, FakeRuleRepo, FakeSettingsRepo,
    FakeSystemMonitor, FakeWorkspace, FixedClock, MemoryFakes, RecordingDeliverer,
    RecordingEventBus, SequentialIdGen, manual_governor, memory_deps, sample_model,
    write_bare_git_dir,
};
use kas_app::{
    CommandDeps, CommandLimits, CommandService, NewProject, ProjectScope, ProjectService, RuleGate,
    RuleInput, RulesService, TaskService,
};
use kas_domain::test_support::abs_path;
use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, AgentWorkspace, CheckKind, CommandClass, CommandId,
    CommandRun, PermissionMode, ProjectIcon, ProjectName, RoleName, RuleCheck, RuleScope, Task,
    TaskCommand, TaskSpec, TaskTitle, WaitMode,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use time::OffsetDateTime;
pub(crate) struct Fx {
    pub deps: kas_app::Deps,
    pub clock: Arc<FixedClock>,
    pub workspace: Arc<FakeWorkspace>,
    pub rules: Arc<RulesService>,
    pub commands: Arc<CommandService>,
    pub runner: Arc<FakeCommandRunner>,
    pub tasks: TaskService,
    pub gate: RuleGate,
    pub project: kas_domain::ProjectId,
    pub worker: AgentId,
    pub worktree: PathBuf,
    pub _git: tempfile::TempDir,
}

pub(crate) async fn fx() -> Fx {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    let bus = Arc::new(RecordingEventBus::new());
    let clock = Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH));
    let workspace = Arc::new(FakeWorkspace::new(abs_path("rule-gate-wt")));
    let mut deps = memory_deps(
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        Arc::new(kas_app::testing::RejectingConnector) as Arc<dyn kas_app::AgentConnector>,
        Arc::clone(&workspace) as Arc<dyn kas_app::Workspace>,
    );
    deps.clock = Arc::clone(&clock) as Arc<dyn kas_app::Clock>;
    deps.ids = Arc::new(SequentialIdGen::new()) as Arc<dyn kas_app::IdGen>;
    let memory = MemoryFakes::new();
    let plan_repo = FakePlanRepo::new();
    let stored = FakeRuleRepo::new(Arc::clone(&memory.records) as Arc<dyn MemoryRepo>);
    let rules = Arc::new(
        RulesService::new(
            deps.clone(),
            memory.deps(),
            Arc::new(stored) as Arc<dyn RuleRepo>,
        )
        .with_plans(Arc::new(plan_repo) as Arc<dyn PlanRepo>),
    );
    let project = ProjectService::new(deps.clone())
        .create(NewProject {
            name: ProjectName::new("Gate").expect("name"),
            root: git.path().to_path_buf(),
            description: None,
            icon: ProjectIcon::Monogram,
        })
        .await
        .expect("project")
        .id();
    let worktree = abs_path("rule-gate-worker");
    let worker = seed_worker(
        &deps,
        project,
        AgentWorkspace::Worktree {
            cwd: worktree.clone(),
            repo: repo_id(&deps, project).await,
            others: Vec::new(),
            read_only: Vec::new(),
        },
    )
    .await;
    let runner = Arc::new(FakeCommandRunner::new());
    let commands = command_service(&deps, &bus, Arc::clone(&runner), Arc::clone(&clock));
    let tasks = TaskService::new(deps.clone());
    let gate = RuleGate::new(Arc::clone(&rules), deps.clone(), Arc::clone(&commands));
    Fx {
        deps,
        clock,
        workspace,
        rules,
        commands,
        runner,
        tasks,
        gate,
        project,
        worker,
        worktree,
        _git: git,
    }
}

async fn repo_id(deps: &kas_app::Deps, project: kas_domain::ProjectId) -> kas_domain::RepoId {
    deps.projects
        .get(project)
        .await
        .expect("project")
        .expect("missing")
        .repos()
        .first()
        .expect("repo")
        .id()
}

async fn seed_worker(
    deps: &kas_app::Deps,
    project: kas_domain::ProjectId,
    workspace: AgentWorkspace,
) -> AgentId {
    let mut agent = Agent::new(
        AgentId::from_uuid(deps.ids.next_uuid()),
        project,
        AgentName::new("gate-worker").expect("name"),
        RoleName::new("core").expect("role"),
        AgentKind::Worker,
        sample_model(),
        PermissionMode::Manual,
    );
    agent.set_workspace(workspace);
    deps.agents.save(&agent).await.expect("agent");
    agent.id()
}

fn command_service(
    deps: &kas_app::Deps,
    bus: &Arc<RecordingEventBus>,
    runner: Arc<FakeCommandRunner>,
    clock: Arc<FixedClock>,
) -> Arc<CommandService> {
    let settings = Arc::new(FakeSettingsRepo::new());
    let monitor = Arc::new(FakeSystemMonitor::new());
    monitor.set_load(FakeSystemMonitor::admitting_load());
    CommandService::new(
        CommandDeps {
            runner: runner as Arc<dyn CommandRunner>,
            monitor: monitor as Arc<dyn SystemMonitor>,
            parsers: Arc::new(FakeProgressParsers::new()) as Arc<dyn ProgressParsers>,
            clock: clock as Arc<dyn kas_app::Clock>,
            ids: Arc::clone(&deps.ids),
            bus: Arc::clone(bus) as Arc<dyn kas_app::EventBus>,
            projects: Arc::clone(&deps.projects),
            agents: Arc::clone(&deps.agents),
            deliverer: Arc::new(RecordingDeliverer::new()) as Arc<dyn kas_app::MessageDeliverer>,
            settings: settings.clone() as Arc<dyn kas_app::SettingsRepo>,
            storage: None,
            run_logs: None,
            output_bytes: None,
            journal: None,
            history: None,
        },
        manual_governor(
            settings as Arc<dyn kas_app::SettingsRepo>,
            CommandLimits::default(),
        ),
    )
}
pub(crate) async fn inplace(fx: &mut Fx) {
    let mut agent = fx
        .deps
        .agents
        .get(fx.worker)
        .await
        .expect("agent")
        .expect("missing");
    agent.set_workspace(AgentWorkspace::InPlace {
        cwd: abs_path("rule-gate-inplace"),
    });
    fx.deps.agents.save(&agent).await.expect("save");
}
pub(crate) async fn task_with(fx: &Fx, files: &[&str]) -> Task {
    let task = fx
        .tasks
        .create(
            fx.project,
            TaskTitle::new("gated work").expect("title"),
            TaskSpec {
                description: "owned paths and tests".into(),
                files: files.iter().copied().map(str::to_owned).collect(),
                steps: Vec::new(),
                acceptance: Vec::new(),
            },
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("task");
    start_owned(fx, task.id()).await
}

async fn start_owned(fx: &Fx, task: kas_domain::TaskId) -> Task {
    let owner = ProjectScope::Owner;
    fx.tasks
        .assign(owner, task, Some(fx.worker))
        .await
        .expect("assign");
    fx.tasks
        .apply(owner, task, TaskCommand::Start)
        .await
        .expect("start")
}

pub(crate) async fn unassigned(fx: &Fx) -> Task {
    fx.tasks
        .create(
            fx.project,
            TaskTitle::new("open").expect("title"),
            TaskSpec::default(),
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("task")
}

pub(crate) async fn enforce(fx: &Fx, title: &str, checks: &[&str]) {
    let view = fx
        .rules
        .add_by_user(
            fx.project,
            RuleInput {
                title: title.into(),
                body: title.into(),
                scope: RuleScope::Project,
                tags: Vec::new(),
                reason: None,
            },
        )
        .await
        .expect("rule");
    let checks = checks
        .iter()
        .map(|id| RuleCheck {
            kind: CheckKind::Daemon,
            reference: (*id).into(),
        })
        .collect();
    fx.rules
        .set_checks(fx.project, view.record.id(), checks)
        .await
        .expect("checks");
}

pub(crate) async fn run_tests(fx: &Fx, argv: &[&str], code: i32) {
    fx.runner.push_script(kas_app::testing::FakeProcessScript {
        lines: Vec::new(),
        exit_code: code,
        delay: None,
        rss_bytes: Some(512),
        pid: Some(1),
    });
    let run = fx
        .commands
        .run(kas_app::RunCommandRequest {
            project: fx.project,
            agent: Some(fx.worker),
            argv: argv.iter().copied().map(String::from).collect(),
            class: Some(CommandClass::Test),
            wait: WaitMode::Detached,
            cwd: None,
            env: Vec::new(),
            secrets: kas_app::ResolvedSecrets::empty(),
            task: None,
            description: None,
        })
        .await
        .expect("run");
    await_finished(&fx.commands, run.id()).await;
}

async fn await_finished(commands: &CommandService, id: CommandId) -> CommandRun {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    loop {
        let run = commands.get(ProjectScope::Owner, id).expect("run");
        if run.status().is_finished() {
            return run;
        }
        assert!(
            tokio::time::Instant::now() <= deadline,
            "timed out {:?}",
            run.status()
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
pub(crate) fn assert_pass(failures: &[kas_app::GateFailure]) {
    assert_eq!(failures, &[] as &[kas_app::GateFailure]);
}

pub(crate) fn details(failures: &[kas_app::GateFailure]) -> Vec<String> {
    failures
        .iter()
        .map(|failure| format!("{} ({}) {}", failure.title, failure.check, failure.detail))
        .collect()
}
