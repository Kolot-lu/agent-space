//! Shared live-agent graph for panic / mailbox-notifier integration tests.

#![allow(clippy::expect_used, clippy::unwrap_used, dead_code)]

use kas_app::testing::{
    FakeConnector, FakeMcpAccess, FakeWorkspace, FixedClock, SequentialIdGen, memory_deps_with_mcp,
    sample_model, write_bare_git_dir,
};
use kas_app::{Deps, NewProject, ProjectService, build_agent_graph};
use kas_domain::{Agent, AgentKind, AgentName, PermissionMode, ProjectIcon, ProjectName, RoleName};
use std::sync::Arc;
use std::time::Duration;
use time::OffsetDateTime;

pub(crate) struct LiveGraph {
    pub(crate) agents: Arc<kas_app::AgentService>,
    pub(crate) mailbox: Arc<kas_app::MailboxService>,
    pub(crate) connector: Arc<FakeConnector>,
    pub(crate) deps: Deps,
    pub(crate) project: kas_domain::ProjectId,
    _root: tempfile::TempDir,
}

pub(crate) async fn live_graph(workspace_tag: &str) -> LiveGraph {
    let root = tempfile::tempdir().unwrap();
    write_bare_git_dir(root.path(), "main");
    let bus = Arc::new(kas_app::testing::RecordingEventBus::new());
    let connector = Arc::new(FakeConnector::new());
    let mcp = Arc::new(FakeMcpAccess::new());
    let workspace = Arc::new(FakeWorkspace::new(
        std::env::temp_dir().join(format!("kas-app-{workspace_tag}-wt")),
    ));
    let mut deps = memory_deps_with_mcp(
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::clone(&workspace) as Arc<dyn kas_app::Workspace>,
        Arc::clone(&mcp) as Arc<dyn kas_app::McpAccess>,
    );
    deps.clock = Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH)) as Arc<dyn kas_app::Clock>;
    deps.ids = Arc::new(SequentialIdGen::new()) as Arc<dyn kas_app::IdGen>;
    let (agents, mailbox) = build_agent_graph(deps.clone());
    let project = ProjectService::new(deps.clone())
        .create(NewProject {
            name: ProjectName::new(workspace_tag).unwrap(),
            root: root.path().to_path_buf(),
            description: None,
            icon: ProjectIcon::Monogram,
        })
        .await
        .unwrap()
        .id();
    LiveGraph {
        agents,
        mailbox,
        connector,
        deps,
        project,
        _root: root,
    }
}

pub(crate) async fn spawn_worker(graph: &LiveGraph, name: &str) -> Agent {
    let agent_name = AgentName::new(name).unwrap();
    let role = RoleName::new("core").unwrap();
    graph
        .agents
        .spawn(
            graph.project,
            agent_name,
            role,
            AgentKind::Worker,
            sample_model(),
            PermissionMode::Manual,
        )
        .await
        .unwrap()
}

pub(crate) async fn spawn_running(graph: &LiveGraph, name: &str) -> Agent {
    let agent = spawn_worker(graph, name).await;
    let prompt = format!("{name}-turn");
    graph
        .agents
        .send_input(kas_app::ProjectScope::Owner, agent.id(), prompt)
        .await
        .unwrap();
    graph
        .agents
        .get(kas_app::ProjectScope::Owner, agent.id())
        .await
        .unwrap()
}

pub(crate) async fn await_prompt_contains(
    connector: &FakeConnector,
    agent: kas_domain::AgentId,
    needle: &str,
) {
    let started = tokio::time::Instant::now();
    loop {
        let prompts = connector.session(agent).unwrap().record().prompts;
        if prompts.iter().any(|text| text.contains(needle)) {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "prompt missing {needle:?}: {prompts:?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
