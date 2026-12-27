//! Relay daemon bootstrap helpers for `kas-daemon` integration tests.

use kas_app::testing::InMemorySecretStore;
use kas_daemon::ProviderClis;
use kas_daemon::{ComposeOptions, Composed, Config};
use kas_protocol::{
    AgentKind, ClientMessage, Command, ModelChoice, NewAgent, PROTOCOL_VERSION, PermissionMode,
    RequestId,
};
use kas_runtime::testing::init_git_repo;
use kas_server::testing::{
    connect, expect_project_response, expect_welcome, send_client, send_request,
};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

pub(crate) fn fake_binary() -> PathBuf {
    let name = format!("fake-acp-agent{}", std::env::consts::EXE_SUFFIX);
    // Prefer CARGO_TARGET_DIR so a Linux Docker run does not pick up a host
    // binary from the bind-mounted default `target/debug`.
    if let Ok(target) = std::env::var("CARGO_TARGET_DIR") {
        let from_target = PathBuf::from(&target).join("debug").join(&name);
        if from_target.is_file() {
            return from_target;
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let candidate = manifest.join("../../target/debug").join(&name);
    if candidate.is_file() {
        return candidate;
    }
    PathBuf::from(name)
}

/// Live agent sessions every test daemon may run at once. Fixed so results do not depend on the
/// host's RAM (the automatic cap is as low as 2 on a small CI runner).
const TEST_LIVE_CAP: u32 = 16;

/// Composes a daemon like [`kas_daemon::compose`], with the live-session cap pinned to
/// [`TEST_LIVE_CAP`] by storing the policy before the daemon starts.
pub(crate) async fn compose(options: ComposeOptions) -> anyhow::Result<Composed> {
    let settings = kas_store::Store::try_open(&options.config.data_dir.join("kas.db"))?.settings();
    let policy = kas_app::SessionPolicy {
        live_cap: kas_app::LiveCap::Manual { cap: TEST_LIVE_CAP },
        ..kas_app::SessionPolicy::default()
    };
    kas_app::SettingsRepo::save_session_policy(&settings, &policy).await?;
    drop(settings);
    kas_daemon::compose(options).await
}

pub(crate) fn make_git_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    init_git_repo(dir.path());
    dir
}

pub(crate) fn compose_options(data: &tempfile::TempDir, token: &str) -> ComposeOptions {
    compose_options_with_script(data.path().to_path_buf(), token, None)
}

/// Composes a daemon over a fresh data dir and creates a "Demo" project in a fresh root.
/// The returned temp dirs must outlive the daemon.
pub(crate) async fn compose_demo_project() -> (
    kas_daemon::Composed,
    kas_domain::Project,
    [tempfile::TempDir; 2],
) {
    let data = tempfile::tempdir().expect("data dir");
    let composed = compose(compose_options(&data, "token"))
        .await
        .expect("compose");
    let root = tempfile::tempdir().expect("project dir");
    let created = kas_app::ProjectService::new(composed.deps.clone())
        .create(kas_app::testing::monogram_new_project(
            "Demo",
            root.path().to_path_buf(),
        ))
        .await
        .expect("create project");
    (composed, created, [data, root])
}

pub(crate) fn compose_options_with_script(
    data_dir: PathBuf,
    token: &str,
    fake_script: Option<PathBuf>,
) -> ComposeOptions {
    let provider_clis = ProviderClis::Isolated(data_dir.join("provider-clis"));
    ComposeOptions {
        config: Config::new(
            data_dir,
            token.to_owned(),
            SocketAddr::from(([127, 0, 0, 1], 0)),
            "fake".to_owned(),
        ),
        fake_binary: Some(fake_binary()),
        fake_script,
        secrets: Some(Arc::new(InMemorySecretStore::new())),
        local_offset: time::UtcOffset::UTC,
        fake_skills_dir: false,
        preview_ports: None,
        provider_clis,
    }
}

pub(crate) fn relay_agent(name: &str, kind: AgentKind) -> NewAgent {
    NewAgent {
        name: name.into(),
        role: "core".into(),
        kind,
        model: ModelChoice {
            provider: "fake".into(),
            model: "fake-model".into(),
            reasoning_effort: None,
        },
        permission_mode: PermissionMode::Manual,
        task: None,
    }
}

pub(crate) struct RelayServer {
    pub(crate) addr: std::net::SocketAddr,
    pub(crate) mcp_tokens: Arc<kas_mcp::TokenRegistry>,
    pub(crate) mcp_router: axum::Router,
}

pub(crate) async fn start_relay_server(
    data_dir: PathBuf,
    token: &str,
    script_path: PathBuf,
) -> RelayServer {
    start_relay_with(compose_options_with_script(
        data_dir,
        token,
        Some(script_path),
    ))
    .await
}

pub(crate) async fn start_relay_with(options: ComposeOptions) -> RelayServer {
    let composed = compose(options).await.expect("compose");
    let mcp_tokens = Arc::clone(&composed.mcp_tokens);
    let (router, listener) = composed.into_router_and_listener();
    let mcp_router = router.clone();
    let addr = spawn_router(listener, router);
    RelayServer {
        addr,
        mcp_tokens,
        mcp_router,
    }
}

/// Creates a project over `/ui` using a fresh git dir kept alive by the returned `TempDir`.
pub(crate) async fn create_project(
    ws: &mut kas_server::testing::WsStream,
    name: &str,
) -> (tempfile::TempDir, kas_protocol::ProjectId) {
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    send_request(
        ws,
        RequestId(1),
        Command::CreateProject {
            name: name.to_owned(),
            path,
            description: None,
            icon: None,
        },
    )
    .await;
    let project_id = expect_project_response(ws, RequestId(1)).await;
    (git, project_id)
}

pub(crate) async fn hello_and_welcome(ws: &mut kas_server::testing::WsStream, token: &str) {
    send_client(
        ws,
        &ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            token: token.to_owned(),
            client: "kas-daemon-test".into(),
        },
    )
    .await;
    expect_welcome(ws).await;
}

/// Composes a daemon, keeps [`kas_app::Deps`], and serves `/ui` + `/mcp`.
pub(crate) async fn compose_serve_with_deps(
    token: &str,
) -> (kas_app::Deps, SocketAddr, tempfile::TempDir) {
    let data = tempfile::tempdir().expect("data dir");
    let composed = compose(compose_options(&data, token))
        .await
        .expect("compose");
    let deps = composed.deps.clone();
    let (app, listener) = composed.into_router_and_listener();
    (deps, spawn_router(listener, app), data)
}

/// Serves a composed daemon and returns its MCP token registry plus the bound address.
pub(crate) fn serve_composed(
    composed: kas_daemon::Composed,
) -> (Arc<kas_mcp::TokenRegistry>, SocketAddr) {
    let tokens = Arc::clone(&composed.mcp_tokens);
    let (router, listener) = composed.into_router_and_listener();
    (tokens, spawn_router(listener, router))
}

/// Serves `app` on an already-bound listener and returns the bound address.
pub(crate) fn spawn_router(listener: tokio::net::TcpListener, app: axum::Router) -> SocketAddr {
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .await
        .expect("serve");
    });
    addr
}

/// Starts a relay server, opens `/ui`, and completes the Hello/Welcome handshake.
pub(crate) async fn connect_relay(
    data_dir: PathBuf,
    token: &str,
    script_path: PathBuf,
) -> (RelayServer, kas_server::testing::WsStream) {
    let relay = start_relay_server(data_dir, token, script_path).await;
    let mut ws = connect(&format!("ws://{}/ui", relay.addr)).await;
    hello_and_welcome(&mut ws, token).await;
    (relay, ws)
}

/// Empty fake script + `/ui` relay + project + coordinator MCP bearer.
pub(crate) struct CoordinatorRelay {
    pub data: tempfile::TempDir,
    pub git: tempfile::TempDir,
    pub relay: RelayServer,
    pub ws: kas_server::testing::WsStream,
    pub project_id: kas_protocol::ProjectId,
}

/// Boots [`CoordinatorRelay`] for MCP→UI broadcast tests.
pub(crate) async fn connect_coordinator_relay(
    project_name: &str,
    mcp_token: &str,
    agent_id: &str,
) -> CoordinatorRelay {
    let data = tempfile::tempdir().expect("data dir");
    let script = super::write_empty_fake_script(data.path());
    let (relay, mut ws) = connect_relay(data.path().to_path_buf(), "ui-token", script).await;
    let (git, project_id) = create_project(&mut ws, project_name).await;
    super::insert_coordinator_token(&relay, mcp_token, &project_id, agent_id);
    CoordinatorRelay {
        data,
        git,
        relay,
        ws,
        project_id,
    }
}
