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

/// A sidecar started by hand never follows the daemon: `kas stop` signals it through the pid
/// in the data folder and returns as soon as it is down, not after the whole wait.
#[cfg(unix)]
#[tokio::test]
async fn signals_a_hand_started_sidecar_and_returns_when_it_is_down() {
    stops_a_stand_in_sidecar(true).await;
}

/// The app starts the sidecar from its own process group: the pid alone has to be enough.
#[cfg(unix)]
#[tokio::test]
async fn signals_a_sidecar_that_is_not_a_group_leader() {
    stops_a_stand_in_sidecar(false).await;
}

#[cfg(unix)]
async fn stops_a_stand_in_sidecar(own_group: bool) {
    let harness = serve_ui(TOKEN, Arc::new(FakeConnector::new())).await;
    let data_dir = tempfile::tempdir().expect("data dir");
    let mut command = tokio::process::Command::new("sleep");
    command.arg("600").kill_on_drop(true);
    if own_group {
        command.process_group(0);
    }
    let mut child = command.spawn().expect("spawn the stand-in sidecar");
    let pid = child.id().expect("pid");
    std::fs::write(data_dir.path().join("connect.pid"), pid.to_string()).expect("pid file");
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let sidecar_addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = child.wait().await;
        drop(listener);
    });

    let mut stop_args = args(harness.addr, sidecar_addr, false);
    stop_args.data_dir = Some(data_dir.path().to_path_buf());
    stop_args.wait = Duration::from_secs(30);
    let started = std::time::Instant::now();
    let (code, out, err) = stop(stop_args).await;
    assert_eq!(code, 0, "stderr={err}");
    assert!(out.contains("Sidecar stopped."), "{out}");
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "returned as soon as the sidecar was down: {:?}",
        started.elapsed()
    );
}
