//! Unit tests for [`CoordinatorService`] on in-memory fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::{
    FakeConnector, FakeMcpAccess, FakeSettingsRepo, FakeWorkspace, RecordingEventBus,
    memory_deps_with_mcp, write_bare_git_dir,
};
use kas_app::{
    AppError, CoordinatorService, Deps, MailboxService, ProjectService, SettingsService,
};
use kas_domain::{
    AgentKind, ModelChoice, ModelDefaults, ModelId, PermissionMode, Project, ProjectName,
    ProviderId,
};
use std::sync::Arc;

struct Fixture {
    deps: Deps,
    connector: Arc<FakeConnector>,
    settings: Arc<SettingsService>,
    coordinator: Arc<CoordinatorService>,
    mailbox: Arc<MailboxService>,
}

fn provider(id: &str) -> ProviderId {
    ProviderId::new(id).expect("provider id")
}

fn model(provider_id: &str) -> ModelChoice {
    ModelChoice {
        provider: provider(provider_id),
        model: ModelId::new("default").expect("model id"),
        reasoning_effort: None,
    }
}

async fn fixture(global_provider: &str) -> Fixture {
    let bus = Arc::new(RecordingEventBus::new());
    let connector = Arc::new(FakeConnector::new());
    connector
        .allow_model(global_provider, "default", &[], true)
        .expect("global catalog");
    let mcp = Arc::new(FakeMcpAccess::new());
    let workspace_root = std::env::temp_dir().join("kas-app-coordinator-service-wt");
    let workspace = Arc::new(FakeWorkspace::new(workspace_root));
    let deps = memory_deps_with_mcp(
        bus,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        workspace as Arc<dyn kas_app::Workspace>,
        mcp as Arc<dyn kas_app::McpAccess>,
    );
    let (agents, mailbox) = kas_app::build_agent_graph(deps.clone());
    let settings = Arc::new(
        SettingsService::load(
            Arc::new(FakeSettingsRepo::new()),
            Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
            ModelDefaults {
                coordinator: model(global_provider),
                worker: model(global_provider),
            },
        )
        .await
        .expect("load settings"),
    );
    let coordinator = Arc::new(CoordinatorService::new(
        deps.clone(),
        agents,
        Arc::clone(&mailbox),
        Arc::clone(&settings),
    ));
    Fixture {
        deps,
        connector,
        settings,
        coordinator,
        mailbox,
    }
}

async fn make_project(fx: &Fixture, name: &str) -> (tempfile::TempDir, Project) {
    let git = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(git.path(), "main");
    let projects = ProjectService::new(fx.deps.clone());
    let project = projects
        .create(
            ProjectName::new(name).expect("project name"),
            git.path().to_path_buf(),
        )
        .await
        .expect("create project");
    (git, project)
}

/// The card's requirement: the coordinator role is not hardcoded to one provider id.
#[tokio::test]
async fn ensure_started_spawns_with_two_different_providers_as_coordinator() {
    let fx = fixture("fake-default").await;
    fx.connector
        .allow_model("fake-one", "default", &[], true)
        .expect("fake-one");
    fx.connector
        .allow_model("fake-two", "default", &[], true)
        .expect("fake-two");
    let (_git_a, project_a) = make_project(&fx, "project-a").await;
    let (_git_b, project_b) = make_project(&fx, "project-b").await;
    fx.settings
        .set_project_defaults(
            project_a.id(),
            Some(ModelDefaults {
                coordinator: model("fake-one"),
                worker: model("fake-one"),
            }),
        )
        .await
        .expect("project a defaults");
    fx.settings
        .set_project_defaults(
            project_b.id(),
            Some(ModelDefaults {
                coordinator: model("fake-two"),
                worker: model("fake-two"),
            }),
        )
        .await
        .expect("project b defaults");

    let agent_a = fx
        .coordinator
        .ensure_started(project_a.id(), PermissionMode::Manual)
        .await
        .expect("project a coordinator");
    let agent_b = fx
        .coordinator
        .ensure_started(project_b.id(), PermissionMode::Manual)
        .await
        .expect("project b coordinator");

    assert_eq!(agent_a.kind(), AgentKind::Coordinator);
    assert_eq!(agent_b.kind(), AgentKind::Coordinator);
    assert_eq!(agent_a.model().provider.as_str(), "fake-one");
    assert_eq!(agent_b.model().provider.as_str(), "fake-two");
}

/// The coordinator must not auto-approve its own tool calls: nobody is guaranteed to be
/// present to answer them, but the UI's "needs you" inbox is where they belong, not a bypass.
#[tokio::test]
async fn spawn_uses_manual_permission_mode() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "manual-permissions").await;

    let agent = fx
        .coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect("ensure_started");

    assert_eq!(
        agent.permission_mode(),
        PermissionMode::Manual,
        "coordinator must spawn with manual permission mode"
    );
}

#[tokio::test]
async fn ensure_started_rejects_provider_without_mcp() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "no-mcp").await;
    // Settings validation requires MCP for coordinator defaults; deny MCP after persist so
    // [`CoordinatorService`] still rejects at spawn time.
    fx.connector
        .allow_model("fake-no-mcp", "default", &[], true)
        .expect("catalog");
    fx.settings
        .set_project_defaults(
            project.id(),
            Some(ModelDefaults {
                coordinator: model("fake-no-mcp"),
                worker: model("fake-no-mcp"),
            }),
        )
        .await
        .expect("project defaults");
    fx.connector.deny_mcp(provider("fake-no-mcp"));

    let err = fx
        .coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect_err("provider without mcp support must be rejected");
    assert!(matches!(err, AppError::Validation(_)), "got: {err:?}");
}

#[tokio::test]
async fn ensure_started_concurrent_calls_create_one_agent() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "concurrent").await;

    let mut handles = Vec::new();
    for _ in 0..8 {
        let coordinator = Arc::clone(&fx.coordinator);
        let project_id = project.id();
        handles.push(tokio::spawn(async move {
            coordinator
                .ensure_started(project_id, PermissionMode::Manual)
                .await
        }));
    }
    for handle in handles {
        handle.await.expect("join").expect("ensure_started");
    }

    let agents = fx
        .deps
        .agents
        .list_by_project(project.id())
        .await
        .expect("list agents");
    let coordinators = agents
        .into_iter()
        .filter(|agent| agent.kind() == AgentKind::Coordinator)
        .count();
    assert_eq!(coordinators, 1, "exactly one coordinator must be created");
}

/// `send` checks the coordinator's cached `Idle` status before calling `send_input`, so it can
/// lose a race against the agent becoming busy again between the check and the actual prompt.
/// When that happens the text must land in the mailbox instead of being dropped with an error.
#[tokio::test]
async fn send_falls_back_to_mailbox_when_idle_check_loses_the_race() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "idle-race").await;

    let agent = fx
        .coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect("ensure_started");
    let session = fx
        .connector
        .session(agent.id())
        .expect("fake session for spawned coordinator");
    // The bootstrap turn is still running; finish it so the agent is `Idle` for `send`'s check.
    session.emit_turn_finished().await;

    // Simulate another turn starting between `send`'s `Idle` check and its `send_input` call.
    session.fail_next_prompt();

    fx.coordinator
        .send(project.id(), "user message".to_owned(), None)
        .await
        .expect("send falls back to the mailbox instead of failing");

    let inbox = fx
        .mailbox
        .inbox(agent.id(), true)
        .await
        .expect("inbox")
        .into_iter()
        .map(|message| message.body().to_owned())
        .collect::<Vec<_>>();
    assert!(
        inbox.contains(&"user message".to_owned()),
        "text lost on the race must be queued through the mailbox: {inbox:?}"
    );
}

#[tokio::test]
async fn send_with_some_auto_spawns_with_auto() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "spawn-auto").await;
    fx.coordinator
        .send(project.id(), "hello".to_owned(), Some(PermissionMode::Auto))
        .await
        .expect("send");
    let agents = fx
        .deps
        .agents
        .list_by_project(project.id())
        .await
        .expect("list");
    let coordinator = agents
        .into_iter()
        .find(|agent| agent.kind() == AgentKind::Coordinator)
        .expect("coordinator");
    assert_eq!(coordinator.permission_mode(), PermissionMode::Auto);
}

#[tokio::test]
async fn send_with_none_spawns_manual() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "spawn-manual").await;
    fx.coordinator
        .send(project.id(), "hello".to_owned(), None)
        .await
        .expect("send");
    let agents = fx
        .deps
        .agents
        .list_by_project(project.id())
        .await
        .expect("list");
    let coordinator = agents
        .into_iter()
        .find(|agent| agent.kind() == AgentKind::Coordinator)
        .expect("coordinator");
    assert_eq!(coordinator.permission_mode(), PermissionMode::Manual);
}

#[tokio::test]
async fn send_keeps_existing_coordinator_mode() {
    let fx = fixture("fake-default").await;
    let (_git, project) = make_project(&fx, "keep-mode").await;
    let first = fx
        .coordinator
        .ensure_started(project.id(), PermissionMode::Manual)
        .await
        .expect("ensure_started");
    assert_eq!(first.permission_mode(), PermissionMode::Manual);
    fx.connector
        .session(first.id())
        .expect("session")
        .emit_turn_finished()
        .await;
    fx.coordinator
        .send(project.id(), "again".to_owned(), Some(PermissionMode::Auto))
        .await
        .expect("send");
    let again = fx
        .deps
        .agents
        .get(first.id())
        .await
        .expect("get")
        .expect("exists");
    assert_eq!(again.permission_mode(), PermissionMode::Manual);
}
