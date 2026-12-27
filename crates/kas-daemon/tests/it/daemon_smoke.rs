//! Compose + `UiServer` smoke: Hello / projects / `SpawnAgent` against a tempdir SQLite DB.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use crate::common::compose;
use kas_daemon::ProviderClis;
use kas_protocol::{AgentKind, AgentStatus, ClientMessage, NewAgent, PROTOCOL_VERSION, RequestId};
use kas_server::testing::{
    connect, create_project_and_await_list, create_spawn_and_list_idle, expect_welcome, send_client,
};
use std::time::Duration;

fn hello(token: &str) -> ClientMessage {
    ClientMessage::Hello {
        protocol_version: PROTOCOL_VERSION,
        token: token.to_owned(),
        client: "kas-daemon-test".into(),
    }
}

fn sample_new_agent() -> NewAgent {
    crate::common::relay_agent("worker", AgentKind::Worker)
}

async fn serve_composed(token: &str) -> (String, tempfile::TempDir) {
    let (_deps, addr, data) = crate::common::compose_serve_with_deps(token).await;
    (format!("ws://{addr}/ui"), data)
}

async fn open_session(token: &str) -> (kas_server::testing::WsStream, tempfile::TempDir) {
    let (url, data) = serve_composed(token).await;
    let mut ws = connect(&url).await;
    send_client(&mut ws, &hello(token)).await;
    expect_welcome(&mut ws).await;
    (ws, data)
}

/// Opens a session and prepares a fresh git dir's path, for the two tests below that each
/// create one project right after connecting.
async fn open_session_with_git_path(
    token: &str,
) -> (
    kas_server::testing::WsStream,
    tempfile::TempDir,
    tempfile::TempDir,
    String,
) {
    let (ws, data) = open_session(token).await;
    let git = crate::common::make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    (ws, data, git, path)
}

#[tokio::test]
async fn hello_create_and_list_projects() {
    let token = "test-token";
    let (mut ws, _data, _git, path) = open_session_with_git_path(token).await;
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
    let (mut ws, _data, _git, path) = open_session_with_git_path(token).await;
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
    let dir = tempfile::tempdir().expect("tempdir");
    let clis = ProviderClis::Isolated(dir.path().to_path_buf());
    let report = kas_daemon::run_doctor(Some(crate::common::fake_binary()), &clis)
        .await
        .expect("doctor");
    assert!(
        report
            .providers
            .iter()
            .filter(|p| p.provider.as_str() != "fake")
            .all(|p| !p.installed),
        "only the fake provider may be found: {report:?}"
    );
    let (lines, ok) = kas_daemon::format_report(&report, |_| true);
    assert!(
        lines
            .iter()
            .any(|line| line.contains("provider fake") && line.contains("ok")),
        "lines: {lines:?}"
    );
    assert!(
        report
            .providers
            .iter()
            .any(|p| p.provider.as_str() == "fake" && p.installed),
        "expected fake provider in report: {report:?}"
    );
    assert!(ok, "doctor should succeed when fake is ok and git exists");
}

#[tokio::test]
async fn compose_writes_default_fake_script_and_runs_recovery() {
    let data = tempfile::tempdir().expect("data dir");
    let composed = compose(crate::common::compose_options(&data, "token"))
        .await
        .expect("compose must call recover_after_crash successfully");
    let script = data.path().join("fake-acp-script.json");
    assert!(
        script.is_file(),
        "compose should write default fake script for serve"
    );
    drop(composed);
}
