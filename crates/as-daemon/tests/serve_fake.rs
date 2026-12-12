//! Compose + `UiServer` smoke: Hello / projects / `SpawnAgent` against a tempdir SQLite DB.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use as_daemon::{ComposeOptions, Config, compose};
use as_protocol::{
    AgentKind, AgentStatus, ClientMessage, ModelChoice, NewAgent, PROTOCOL_VERSION, PermissionMode,
    RequestId,
};
use as_runtime::testing::init_git_repo;
use as_server::testing::{
    connect, create_project_and_await_list, create_spawn_and_list_idle, expect_welcome, send_client,
};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;
use tokio::net::TcpListener;

fn fake_binary() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let candidate = manifest.join("../../target/debug/fake-acp-agent");
    if candidate.is_file() {
        return candidate;
    }
    if let Ok(target) = std::env::var("CARGO_TARGET_DIR") {
        let from_target = PathBuf::from(target).join("debug/fake-acp-agent");
        if from_target.is_file() {
            return from_target;
        }
    }
    PathBuf::from("fake-acp-agent")
}

fn make_git_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    init_git_repo(dir.path());
    dir
}

fn compose_options(data: &tempfile::TempDir, token: &str) -> ComposeOptions {
    ComposeOptions {
        config: Config::new(
            data.path().to_path_buf(),
            token.to_owned(),
            SocketAddr::from(([127, 0, 0, 1], 0)),
            "fake".to_owned(),
        ),
        fake_binary: Some(fake_binary()),
        fake_script: None,
    }
}

async fn serve_composed(token: &str) -> (String, tempfile::TempDir) {
    let data = tempfile::tempdir().expect("data dir");
    let composed = compose(compose_options(&data, token))
        .await
        .expect("compose");
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let app = composed.server.router();
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve");
    });
    (format!("ws://{addr}/ui"), data)
}

fn hello(token: &str) -> ClientMessage {
    ClientMessage::Hello {
        protocol_version: PROTOCOL_VERSION,
        token: token.to_owned(),
        client: "as-daemon-test".into(),
    }
}

fn sample_new_agent() -> NewAgent {
    NewAgent {
        name: "worker".into(),
        role: "core".into(),
        kind: AgentKind::Worker,
        model: ModelChoice {
            provider: "fake".into(),
            model: "fake-model".into(),
            reasoning_effort: None,
        },
        permission_mode: PermissionMode::Manual,
        task: None,
    }
}

async fn open_session(token: &str) -> (as_server::testing::WsStream, tempfile::TempDir) {
    let (url, data) = serve_composed(token).await;
    let mut ws = connect(&url).await;
    send_client(&mut ws, &hello(token)).await;
    expect_welcome(&mut ws).await;
    (ws, data)
}

#[tokio::test]
async fn hello_create_and_list_projects() {
    let token = "test-token";
    let (mut ws, _data) = open_session(token).await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let result =
        create_project_and_await_list(&mut ws, "Demo", path, RequestId(1), RequestId(2), false)
            .await;
    assert!(
        result.listed,
        "ListProjects should contain the created project"
    );
}

#[tokio::test]
async fn hello_create_project_spawn_agent_reaches_idle() {
    let token = "test-token";
    let (mut ws, _data) = open_session(token).await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = tokio::time::timeout(
        Duration::from_secs(30),
        create_spawn_and_list_idle(&mut ws, path, sample_new_agent()),
    )
    .await
    .expect("SpawnAgent timed out");
    assert_eq!(agent.name, "worker");
    assert_eq!(agent.status, AgentStatus::Idle);
    assert_eq!(agent.model.provider, "fake");
}

#[tokio::test]
async fn doctor_fake_ok() {
    let report = as_daemon::run_doctor(Some(fake_binary()))
        .await
        .expect("doctor");
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.contains("provider fake") && line.contains("ok")),
        "lines: {:?}",
        report.lines
    );
    assert!(
        report.ok,
        "doctor should succeed when fake is ok and git exists"
    );
}

#[tokio::test]
async fn compose_writes_default_fake_script_and_runs_recovery() {
    let data = tempfile::tempdir().expect("data dir");
    let composed = compose(compose_options(&data, "token"))
        .await
        .expect("compose must call recover_after_crash successfully");
    let script = data.path().join("fake-acp-script.json");
    assert!(
        script.is_file(),
        "compose should write default fake script for serve"
    );
    drop(composed);
}
