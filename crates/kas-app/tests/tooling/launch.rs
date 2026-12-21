//! Worker launch fills `extra_mcp` by role, enabled flag and resolved secrets.

use super::support::{name, owner, role, stdio_roles};
use kas_app::testing::{
    FakeConnector, FakeEnvFiles, FakeRepoFiles, FakeSecretRepo, FakeToolingRepo, FakeWorkspace,
    InMemorySecretStore, RecordingEventBus, memory_deps_with_mcp, monogram_new_project,
    sample_model, write_bare_git_dir,
};
use kas_app::{
    AgentService, EventBus, LaunchTransport, MailboxService, NewSecret, ProjectService,
    SecretStore, SecretsService, ToolingService, build_agent_graph,
};
use kas_domain::{
    AgentKind, AgentName, EnvBinding, EnvValue, McpServerInput, PermissionMode, RoleFilter,
    SecretEnv, SecretId, SecretName, SecretScope, SecretValue, ToolSource,
};
use std::sync::Arc;
use uuid::Uuid;

const LEAK: &str = "launch-mcp-secret-value-github";

struct LaunchFx {
    tooling: Arc<ToolingService>,
    secrets: SecretsService,
    agents: Arc<AgentService>,
    connector: Arc<FakeConnector>,
    project: kas_domain::ProjectId,
    _mailbox: Arc<MailboxService>,
    _git: tempfile::TempDir,
}

async fn launch_fx() -> LaunchFx {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    let bus = Arc::new(RecordingEventBus::new());
    let connector = Arc::new(FakeConnector::new());
    connector
        .allow_model("claude", "opus", &[], true)
        .expect("model");
    let workspace = Arc::new(FakeWorkspace::new(
        std::env::temp_dir().join("kas-tooling-launch"),
    ));
    let deps = memory_deps_with_mcp(
        Arc::clone(&bus) as Arc<dyn EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        workspace as Arc<dyn kas_app::Workspace>,
        Arc::new(kas_app::testing::FakeMcpAccess::new()) as Arc<dyn kas_app::McpAccess>,
    );
    let project = ProjectService::new(deps.clone())
        .create(monogram_new_project("Launch", git.path().to_path_buf()))
        .await
        .expect("project");
    let secrets = SecretsService::new(
        deps.clone(),
        Arc::new(FakeSecretRepo::new()),
        Arc::new(FakeEnvFiles::new()),
        Arc::new(InMemorySecretStore::new()) as Arc<dyn SecretStore>,
    );
    let tooling = Arc::new(ToolingService::new(
        deps.clone(),
        Arc::new(FakeToolingRepo::new()) as Arc<dyn kas_app::ports::ToolingRepo>,
        Arc::new(FakeRepoFiles::new()) as Arc<dyn kas_app::ports::RepoFiles>,
        Arc::new(secrets.clone()),
        Arc::new(kas_app::testing::FakeSkillFiles::new()) as Arc<dyn kas_app::ports::SkillFiles>,
        git.path().join(".kas-data"),
    ));
    let (agents, mailbox) = build_agent_graph(deps);
    agents.bind_tooling(Arc::clone(&tooling));
    LaunchFx {
        tooling,
        secrets,
        agents,
        connector,
        project: project.id(),
        _mailbox: mailbox,
        _git: git,
    }
}

async fn store_secret(fx: &LaunchFx) -> SecretId {
    fx.secrets
        .create(
            fx.project,
            NewSecret {
                name: SecretName::new("GITHUB_PAT").expect("name"),
                description: "launch pat".into(),
                scope: SecretScope::Project,
                env: SecretEnv::new("default").expect("env"),
                roles: None,
            },
            SecretValue::new(LEAK).expect("value"),
        )
        .await
        .expect("secret")
        .id()
}

fn secret_input(server: &str, secret: SecretId, roles: RoleFilter) -> McpServerInput {
    stdio_roles(
        server,
        vec![
            EnvBinding::env(
                "GITHUB_PERSONAL_ACCESS_TOKEN",
                EnvValue::Secret { id: secret },
            )
            .expect("env"),
        ],
        roles,
    )
}

async fn spawn_role(fx: &LaunchFx, worker: &str, worker_role: &str) -> kas_app::LaunchSpec {
    fx.agents
        .spawn(
            fx.project,
            AgentName::new(worker).expect("name"),
            role(worker_role),
            AgentKind::Worker,
            sample_model(),
            PermissionMode::Manual,
        )
        .await
        .expect("spawn");
    fx.connector.launches().pop().expect("launch")
}

#[tokio::test]
async fn matching_role_gets_resolved_secret() {
    let fx = launch_fx().await;
    let secret = store_secret(&fx).await;
    fx.tooling
        .add_server(
            owner(),
            fx.project,
            secret_input("github", secret, RoleFilter::All),
            ToolSource::User,
        )
        .await
        .expect("add");
    let spec = spawn_role(&fx, "core-worker", "core").await;
    assert_eq!(spec.extra_mcp.len(), 1);
    assert_eq!(spec.extra_mcp[0].name.as_str(), "github");
    match &spec.extra_mcp[0].transport {
        LaunchTransport::Stdio { env, .. } => {
            assert_eq!(
                env.get("GITHUB_PERSONAL_ACCESS_TOKEN").map(String::as_str),
                Some(LEAK)
            );
        }
        http @ LaunchTransport::Http { .. } => panic!("expected stdio, got {http:?}"),
    }
    let debug = format!("{spec:?}");
    assert!(!debug.contains(LEAK), "{debug}");
}

#[tokio::test]
async fn other_role_and_disabled_server_are_omitted() {
    let fx = launch_fx().await;
    let secret = store_secret(&fx).await;
    fx.tooling
        .add_server(
            owner(),
            fx.project,
            secret_input("front", secret, RoleFilter::Roles(vec![role("frontend")])),
            ToolSource::User,
        )
        .await
        .expect("add front");
    fx.tooling
        .add_server(
            owner(),
            fx.project,
            secret_input("github", secret, RoleFilter::All),
            ToolSource::User,
        )
        .await
        .expect("add github");
    fx.tooling
        .set_server_enabled(owner(), fx.project, &name("github"), false)
        .await
        .expect("disable");
    let spec = spawn_role(&fx, "core-worker", "core").await;
    assert!(spec.extra_mcp.is_empty(), "{:?}", spec.extra_mcp);
}

#[tokio::test]
async fn missing_secret_launches_without_that_server() {
    let fx = launch_fx().await;
    let missing = SecretId::from_uuid(Uuid::from_u128(0x51ee));
    fx.tooling
        .add_server(
            owner(),
            fx.project,
            secret_input("github", missing, RoleFilter::All),
            ToolSource::User,
        )
        .await
        .expect("add");
    let spec = spawn_role(&fx, "core-worker", "core").await;
    assert!(spec.extra_mcp.is_empty(), "{:?}", spec.extra_mcp);
}
