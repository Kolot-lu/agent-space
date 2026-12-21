//! Shared fixture for usage service tests.

use kas_app::ports::{FeedRepo, UsageRepo};
use kas_app::testing::{
    FakeConnector, FakeUsageRepo, FixedClock, InMemoryFeedRepo, RecordingEventBus,
    memory_deps_with_mcp, monogram_new_project, sample_model, write_bare_git_dir,
};
use kas_app::{
    AgentService, AppEvent, Clock, Deps, ProjectScope, ProjectService, UsageService,
    build_agent_graph,
};
use kas_domain::{
    AgentEventKind, AgentKind, AgentName, BudgetLevel, PermissionMode, RoleName, TokenUsage,
};
use std::sync::Arc;
use time::{Duration, OffsetDateTime, UtcOffset};

pub(super) struct Fx {
    pub deps: Deps,
    pub bus: Arc<RecordingEventBus>,
    pub connector: Arc<FakeConnector>,
    pub clock: Arc<FixedClock>,
    pub repo: Arc<FakeUsageRepo>,
    pub usage: Arc<UsageService>,
    pub agents: Arc<AgentService>,
    pub project: kas_domain::ProjectId,
    _git: tempfile::TempDir,
}

pub(super) async fn fixture() -> Fx {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    let clock = Arc::new(FixedClock::new(
        OffsetDateTime::UNIX_EPOCH + Duration::days(20_000),
    ));
    let bus = Arc::new(RecordingEventBus::new());
    let connector = Arc::new(FakeConnector::new());
    let workspace = Arc::new(kas_app::testing::FakeWorkspace::new(
        std::env::temp_dir().join("kas-app-usage-wt"),
    ));
    let mcp = Arc::new(kas_app::testing::FakeMcpAccess::new());
    let mut deps = memory_deps_with_mcp(
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        workspace as Arc<dyn kas_app::ports::Workspace>,
        mcp as Arc<dyn kas_app::ports::McpAccess>,
    );
    deps.clock = Arc::clone(&clock) as Arc<dyn Clock>;
    let root = git.path().to_path_buf();
    let project = ProjectService::new(deps.clone())
        .create(monogram_new_project("Usage ledger", root))
        .await
        .expect("project");
    let feed = Arc::new(InMemoryFeedRepo::new());
    let repo = Arc::new(FakeUsageRepo::with_tasks(Arc::clone(&deps.tasks)));
    let usage = UsageService::new(
        deps.clone(),
        Arc::clone(&repo) as Arc<dyn UsageRepo>,
        feed as Arc<dyn FeedRepo>,
        UtcOffset::UTC,
    );
    let (agents, _) = build_agent_graph(deps.clone());
    usage.bind_agents(&agents);
    agents.bind_usage(Arc::clone(&usage));
    Fx {
        deps,
        bus,
        connector,
        clock,
        repo,
        usage,
        agents,
        project: project.id(),
        _git: git,
    }
}

pub(super) fn tokens(n: u64) -> TokenUsage {
    TokenUsage {
        input: n,
        output: 0,
        cache_read: 0,
        cache_write: 0,
    }
}

pub(super) async fn try_spawn_role(
    fx: &Fx,
    name: &str,
    role: &str,
) -> Result<kas_domain::Agent, kas_app::AppError> {
    fx.agents
        .spawn(
            fx.project,
            AgentName::new(name).expect("name"),
            RoleName::new(role).expect("role"),
            AgentKind::Worker,
            sample_model(),
            PermissionMode::Manual,
        )
        .await
}

pub(super) async fn spawn_role(fx: &Fx, name: &str, role: &str) -> kas_domain::Agent {
    try_spawn_role(fx, name, role).await.expect("spawn")
}

pub(super) async fn run_turn(fx: &Fx, agent: &kas_domain::Agent, billed: u64) {
    fx.agents
        .send_input(ProjectScope::Owner, agent.id(), "go".into())
        .await
        .expect("prompt");
    let session = fx.connector.session(agent.id()).expect("session");
    session
        .emit(AgentEventKind::Usage {
            usage: tokens(billed),
        })
        .await;
}

pub(super) fn budget_events(fx: &Fx) -> usize {
    fx.bus
        .published()
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                AppEvent::UsageBudget { status, .. } if status.level() == BudgetLevel::Warning
                    || status.level() == BudgetLevel::Exceeded
            )
        })
        .count()
}
