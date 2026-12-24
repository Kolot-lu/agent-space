//! `kas stop` against a live `/ui` server: nothing running, idle stop, busy refusal and force,
//! and waiting for a sidecar that follows the daemon.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::testing::FakeConnector;
use kas_daemon::{StopCliArgs, run_stop_io};
use kas_domain::{AgentCommand, AgentId};
use kas_server::testing::{
    UiHarness, connect, create_spawn_and_list_idle, expect_welcome, hello_message,
    sample_new_agent, send_client, serve_ui,
};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;

const TOKEN: &str = "stop-token";

/// A free loopback address nothing listens on.
async fn free_addr() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    listener.local_addr().expect("addr")
}

fn args(bind: SocketAddr, sidecar: SocketAddr, force: bool) -> StopCliArgs {
    StopCliArgs {
        bind,
        token: Some(TOKEN.into()),
        data_dir: None,
        force,
        sidecar: Some(sidecar),
        wait: Duration::from_secs(5),
    }
}

async fn stop(args: StopCliArgs) -> (u8, String, String) {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = run_stop_io(args, &mut out, &mut err).await;
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

/// Spawns an agent through `/ui` and marks it as running a turn.
async fn busy_agent(harness: &UiHarness) {
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello_message(TOKEN, "stop-test")).await;
    expect_welcome(&mut ws).await;
    let git = crate::common::make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    let id: AgentId = agent.id.as_str().parse().expect("agent id");
    let mut stored = harness
        .deps
        .agents
        .get(id)
        .await
        .expect("load")
        .expect("agent");
    stored
        .apply(AgentCommand::TurnStarted)
        .expect("idle -> running");
    harness.deps.agents.save(&stored).await.expect("save");
}

#[tokio::test]
async fn nothing_running_is_reported() {
    let (code, _out, err) = stop(args(free_addr().await, free_addr().await, false)).await;
    assert_eq!(code, 1, "stderr={err}");
    assert!(err.contains("no KAS daemon is running"), "{err}");
}

#[tokio::test]
async fn idle_daemon_stops_and_its_port_is_free() {
    let harness = serve_ui(TOKEN, Arc::new(FakeConnector::new())).await;
    let (code, out, err) = stop(args(harness.addr, free_addr().await, false)).await;
    assert_eq!(code, 0, "stderr={err}");
    assert!(out.contains("KAS daemon stopped."), "{out}");
    assert!(harness.shutdown.is_requested());
    TcpListener::bind(harness.addr)
        .await
        .expect("the daemon port is free again");
}

#[tokio::test]
async fn busy_daemon_needs_force() {
    let harness = serve_ui(TOKEN, Arc::new(FakeConnector::new())).await;
    busy_agent(&harness).await;
    let (code, _out, err) = stop(args(harness.addr, free_addr().await, false)).await;
    assert_eq!(code, 3, "stderr={err}");
    assert!(err.contains("kas stop --force"), "{err}");
    assert!(!harness.shutdown.is_requested());

    let (code, out, err) = stop(args(harness.addr, free_addr().await, true)).await;
    assert_eq!(code, 0, "stderr={err}");
    assert!(out.contains("KAS daemon stopped."), "{out}");
}

#[tokio::test]
async fn waits_for_a_sidecar_that_follows_the_daemon() {
    let harness = serve_ui(TOKEN, Arc::new(FakeConnector::new())).await;
    let sidecar = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let sidecar_addr = sidecar.local_addr().expect("addr");
    let daemon_stopped = harness.shutdown.clone();
    tokio::spawn(async move {
        daemon_stopped.wait().await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        drop(sidecar);
    });
    let (code, out, err) = stop(args(harness.addr, sidecar_addr, false)).await;
    assert_eq!(code, 0, "stderr={err}");
    assert!(out.contains("Sidecar stopped."), "{out}");
}
