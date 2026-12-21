//! Shared fixture for limit-service tests.

use kas_app::testing::{
    FakeConnector, FakeMcpAccess, FakeWorkspace, FixedClock, RecordingEventBus,
    rejecting_memory_deps, sample_model, write_bare_git_dir,
};
use kas_app::{
    AgentConnector, AgentService, CONTINUE_PROMPT, Clock, Deps, EventBus, LimitService, McpAccess,
    NewProject, ProjectService, ProviderAvailability, ProviderInfo, RecordingDelay, Workspace,
};
use kas_domain::{
    Agent, AgentCommand, AgentId, AgentKind, AgentName, AgentWorkspace, LimitKind, PermissionMode,
    Project, ProjectIcon, ProjectName, ProviderId, RoleName, SessionId,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use time::{Duration as TimeDuration, OffsetDateTime, UtcOffset};

pub(super) struct LimitFx {
    pub(super) deps: Deps,
    pub(super) clock: Arc<FixedClock>,
    pub(super) connector: Arc<FakeConnector>,
    pub(super) agents: Arc<AgentService>,
    pub(super) limits: Arc<LimitService>,
    pub(super) delay: Arc<RecordingDelay>,
    pub(super) project: Project,
    _git: tempfile::TempDir,
}

pub(super) fn continue_prompt() -> &'static str {
    CONTINUE_PROMPT
}

pub(super) async fn fixture() -> LimitFx {
    let recorded = Arc::new(RecordingDelay::new());
    let delay: Arc<dyn kas_app::Delay> = Arc::clone(&recorded) as Arc<dyn kas_app::Delay>;
    let bus: Arc<dyn EventBus> = Arc::new(RecordingEventBus::new());
    let connector = Arc::new(FakeConnector::new());
    connector.register_info(ProviderInfo {
        id: ProviderId::new("claude").unwrap(),
        display_name: "Claude".into(),
        supports_mcp: true,
        availability: ProviderAvailability::Available,
        skills_dir: None,
        env_deny: None,
    });
    let mut deps = rejecting_memory_deps(Arc::clone(&bus));
    deps.connector = Arc::clone(&connector) as Arc<dyn AgentConnector>;
    deps.workspace = Arc::new(FakeWorkspace::new(PathBuf::from("limit-wt"))) as Arc<dyn Workspace>;
    deps.mcp = Arc::new(FakeMcpAccess::new()) as Arc<dyn McpAccess>;
    let clock = Arc::new(FixedClock::new(
        OffsetDateTime::UNIX_EPOCH + TimeDuration::hours(12),
    ));
    deps.clock = Arc::clone(&clock) as Arc<dyn Clock>;
    let (agents, mailbox) = kas_app::build_agent_graph(deps.clone());
    let limits = LimitService::with_delay(
        deps.clone(),
        Arc::clone(&agents),
        Arc::clone(&mailbox),
        UtcOffset::UTC,
        delay,
    );
    let git = tempfile::tempdir().unwrap();
    write_bare_git_dir(git.path(), "main");
    let project = ProjectService::new(deps.clone())
        .create(NewProject {
            name: ProjectName::new("Limits").unwrap(),
            root: git.path().to_path_buf(),
            description: None,
            icon: ProjectIcon::Monogram,
        })
        .await
        .unwrap();
    LimitFx {
        deps,
        clock,
        connector,
        agents,
        limits,
        delay: recorded,
        project,
        _git: git,
    }
}

pub(super) async fn seed_waiting(
    fx: &LimitFx,
    name: &str,
    kind: AgentKind,
    resets_at: Option<OffsetDateTime>,
) -> Agent {
    let label = AgentName::new(name).unwrap();
    let role = RoleName::new("limit-role").unwrap();
    let mut agent = Agent::new(
        AgentId::from_uuid(fx.deps.ids.next_uuid()),
        fx.project.id(),
        label,
        role,
        kind,
        sample_model(),
        PermissionMode::AcceptEdits,
    );
    agent.set_workspace(AgentWorkspace::InPlace {
        cwd: fx.project.root().to_path_buf(),
    });
    agent.set_session(SessionId::new(format!("sess-{name}")).unwrap());
    for command in [
        AgentCommand::Start,
        AgentCommand::SessionReady,
        AgentCommand::TurnStarted,
        AgentCommand::LimitHit {
            provider: agent.model().provider.clone(),
            resets_at,
        },
    ] {
        agent.apply(command).unwrap();
    }
    fx.deps.agents.save(&agent).await.unwrap();
    agent
}

/// Puts a live Idle agent into [`kas_domain::AgentStatus::WaitingLimit`] and returns it.
pub(super) async fn spawn_into_waiting(fx: &LimitFx, name: &str) -> Agent {
    let label = AgentName::new(name).unwrap();
    let role = RoleName::new("limit-worker").unwrap();
    let model = sample_model();
    let spawned = fx
        .agents
        .spawn(
            fx.project.id(),
            label,
            role,
            AgentKind::Worker,
            model,
            PermissionMode::AcceptEdits,
        )
        .await
        .unwrap();
    apply_limit_hit(fx, spawned.id(), None).await
}

pub(super) async fn apply_limit_hit(
    fx: &LimitFx,
    id: AgentId,
    resets_at: Option<OffsetDateTime>,
) -> Agent {
    let mut agent = fx.deps.agents.get(id).await.unwrap().unwrap();
    match agent.status() {
        kas_domain::AgentStatus::WaitingLimit { .. } => return agent,
        kas_domain::AgentStatus::Idle => {
            agent.apply(AgentCommand::TurnStarted).unwrap();
        }
        kas_domain::AgentStatus::Running => {}
        other => panic!("apply_limit_hit from {other:?}"),
    }
    let provider = agent.model().provider.clone();
    agent
        .apply(AgentCommand::LimitHit {
            provider,
            resets_at,
        })
        .unwrap();
    fx.deps.agents.save(&agent).await.unwrap();
    agent
}

pub(super) async fn hit(
    fx: &LimitFx,
    agent: &Agent,
    kind: LimitKind,
    resets_at: Option<OffsetDateTime>,
) {
    fx.limits
        .on_limit_hit(agent.id(), kind, resets_at)
        .await
        .unwrap();
}

pub(super) fn advance(fx: &LimitFx, duration: Duration) {
    fx.clock.advance(duration);
}

pub(super) fn now(fx: &LimitFx) -> OffsetDateTime {
    Clock::now(fx.clock.as_ref())
}

pub(super) async fn make_timer_due(fx: &LimitFx) {
    let mut timer = fx.limits.list().await.unwrap().remove(0);
    timer.next_check_at = now(fx);
    fx.deps.limit_timers.save(&timer).await.unwrap();
}

pub(super) async fn inbox_bodies(fx: &LimitFx, agent: AgentId) -> Vec<String> {
    fx.deps
        .messages
        .inbox(agent, false)
        .await
        .unwrap()
        .into_iter()
        .map(|message| message.body().to_owned())
        .collect()
}

pub(super) fn provider() -> ProviderId {
    ProviderId::new("claude").unwrap()
}
