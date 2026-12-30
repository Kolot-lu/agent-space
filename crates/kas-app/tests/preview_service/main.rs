//! [`PreviewService`] tests on fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod cadence;
mod forward;
mod noise;
mod screenshots;
mod support;

use kas_app::{AppEvent, ProjectScope, ServerState};
use kas_domain::{BindScope, ServerKind};
use std::time::Duration;
use support::{fixture, socket};

#[tokio::test]
async fn owned_through_the_process_tree() {
    let fx = fixture().await;
    fx.root(fx.a, &[100], &[]);
    fx.procs.set(100, 1, None, &["agent"]);
    fx.procs.set(200, 100, None, &["sh"]);
    fx.procs.set(
        300,
        200,
        Some("/elsewhere"),
        &["node", "/p/.bin/vite", "--port", "5173"],
    );
    fx.listening
        .set(vec![socket(300, 5173, BindScope::Loopback)]);
    let servers = fx.list(fx.a).await;
    assert_eq!(servers.len(), 1);
    let server = &servers[0];
    assert_eq!((server.port, server.pid), (5173, 300));
    assert_eq!(server.kind, ServerKind::Frontend);
    assert_eq!(server.label, "frontend dev server");
    assert_eq!(server.command, "node /p/.bin/vite --port");
    assert_eq!(server.state, ServerState::Up);
    assert!(!server.shared);
    assert_eq!(fx.list(fx.b).await, Vec::new());
}

#[tokio::test]
async fn reparented_process_is_owned_by_cwd() {
    let fx = fixture().await;
    fx.root(fx.a, &[100], &["/wt/a"]);
    fx.root(fx.b, &[], &["/wt/b"]);
    fx.procs.set(
        400,
        1,
        Some("/wt/a/app/web"),
        &["python3", "-m", "http.server", "8000"],
    );
    fx.listening.set(vec![socket(400, 8000, BindScope::Any)]);
    let servers = fx.list(fx.a).await;
    assert_eq!(servers.len(), 1);
    assert_eq!(servers[0].kind, ServerKind::Static);
    assert_eq!(servers[0].bind, BindScope::Any);
    assert_eq!(fx.list(fx.b).await, Vec::new());
}

#[tokio::test]
async fn a_cwd_prefix_is_not_a_path_prefix() {
    let fx = fixture().await;
    fx.root(fx.a, &[], &["/wt/a"]);
    fx.procs.set(400, 1, Some("/wt/abc"), &["node", "x"]);
    fx.listening
        .set(vec![socket(400, 9000, BindScope::Loopback)]);
    assert_eq!(fx.list(fx.a).await, Vec::new());
}

#[tokio::test]
async fn two_matching_agents_share_the_server() {
    let fx = fixture().await;
    fx.root(fx.a, &[], &["/shared"]);
    fx.root(fx.b, &[], &["/shared"]);
    fx.procs
        .set(500, 1, Some("/shared"), &["node", "server.js"]);
    fx.listening
        .set(vec![socket(500, 8081, BindScope::Loopback)]);
    for agent in [fx.a, fx.b] {
        let servers = fx.list(agent).await;
        assert_eq!(servers.len(), 1);
        assert!(servers[0].shared);
    }
}

#[tokio::test]
async fn excluded_sockets_are_never_listed() {
    let fx = fixture().await;
    fx.root(fx.a, &[100], &[]);
    fx.procs.set(100, 1, None, &["agent"]);
    for pid in [150, 201] {
        fx.procs.set(pid, 100, None, &["node"]);
    }
    fx.listening.set(vec![
        socket(201, 80, BindScope::Any),
        socket(201, 1023, BindScope::Any),
        socket(201, 7420, BindScope::Loopback),
        socket(201, 7430, BindScope::Loopback),
        socket(201, 7777, BindScope::Loopback),
        socket(150, 4000, BindScope::Loopback),
        socket(201, 4001, BindScope::Loopback),
    ]);
    let servers = fx.list(fx.a).await;
    let ports: Vec<u16> = servers.iter().map(|server| server.port).collect();
    assert_eq!(ports, vec![4001]);
}

#[tokio::test]
async fn event_only_when_the_set_changes() {
    let fx = fixture().await;
    fx.root(fx.a, &[], &["/wt/a"]);
    fx.procs.set(600, 1, Some("/wt/a"), &["cargo", "run"]);
    fx.listening
        .set(vec![socket(600, 8080, BindScope::Loopback)]);
    fx.service.scan().await.expect("scan");
    assert_eq!(fx.changes(fx.a).len(), 1);
    fx.clock.advance(Duration::from_secs(30));
    fx.service.scan().await.expect("scan again");
    fx.service.scan().await.expect("and again");
    assert_eq!(fx.changes(fx.a).len(), 1, "same set, no new event");
    let first = &fx.changes(fx.a)[0];
    assert_eq!(first[0].label, "backend API");
    fx.listening.set(vec![]);
    fx.service.scan().await.expect("stopped");
    let events = fx.changes(fx.a);
    assert_eq!(events.len(), 2);
    assert_eq!(events[1][0].state, ServerState::Stopped);
    assert!(fx.published().iter().all(|event| matches!(
        event,
        AppEvent::PreviewServersChanged { agent, .. } if *agent == fx.a
    )));
}

#[tokio::test]
async fn stopped_entries_are_kept_for_ten_minutes() {
    let fx = fixture().await;
    fx.root(fx.a, &[], &["/wt/a"]);
    fx.procs.set(700, 1, Some("/wt/a"), &["node", "x"]);
    fx.listening
        .set(vec![socket(700, 3000, BindScope::Loopback)]);
    fx.service.scan().await.expect("up");
    fx.listening.set(vec![]);
    fx.service.scan().await.expect("stopped");
    fx.clock.advance(Duration::from_secs(9 * 60 + 59));
    assert_eq!(fx.list(fx.a).await.len(), 1);
    fx.clock.advance(Duration::from_secs(2));
    let after = fx.list(fx.a).await;
    assert_eq!(after, Vec::new());
    let events = fx.changes(fx.a);
    assert_eq!(events.last().expect("last").len(), 0);
}

#[tokio::test]
async fn a_restarted_server_comes_back_up() {
    let fx = fixture().await;
    fx.root(fx.a, &[], &["/wt/a"]);
    fx.procs.set(800, 1, Some("/wt/a"), &["node", "x"]);
    fx.listening
        .set(vec![socket(800, 3000, BindScope::Loopback)]);
    fx.service.scan().await.expect("up");
    fx.listening.set(vec![]);
    fx.service.scan().await.expect("stopped");
    fx.listening
        .set(vec![socket(800, 3000, BindScope::Loopback)]);
    let servers = fx.list(fx.a).await;
    assert_eq!(servers[0].state, ServerState::Up);
    assert_eq!(fx.changes(fx.a).len(), 3);
}

#[tokio::test]
async fn running_command_pids_count_as_roots() {
    let fx = fixture().await;
    fx.root(fx.a, &[], &[]);
    fx.procs.set(900, 1, None, &["npm", "run", "dev"]);
    fx.procs.set(901, 900, None, &["node", "vite"]);
    fx.listening
        .set(vec![socket(901, 5173, BindScope::Loopback)]);
    assert_eq!(fx.list(fx.a).await, Vec::new());
    fx.service.on_event(&support::running_command(fx.a, 900));
    assert_eq!(fx.list(fx.a).await.len(), 1);
}

#[tokio::test]
async fn unknown_agent_is_not_found() {
    let fx = fixture().await;
    let missing = kas_domain::AgentId::from_uuid(uuid::Uuid::from_u128(999));
    let err = fx
        .service
        .list(ProjectScope::Owner, missing)
        .await
        .expect_err("missing");
    assert!(matches!(err, kas_app::AppError::NotFound { .. }));
}
