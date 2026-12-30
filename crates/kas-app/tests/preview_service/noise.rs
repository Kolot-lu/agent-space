//! Test runs and stopped servers stay out of an agent's server list.

use crate::support::{fixture, running_command_of, socket};
use kas_app::ServerState;
use kas_domain::{BindScope, CommandClass};
use std::time::Duration;

#[tokio::test]
async fn sockets_of_a_test_run_are_not_listed() {
    let fx = fixture().await;
    fx.root(fx.a, &[], &[]);
    fx.procs
        .set(900, 1, None, &["sh", "-c", "cargo nextest run"]);
    fx.procs.set(901, 900, None, &["cargo-nextest", "run"]);
    fx.procs.set(902, 901, None, &["it-1f", "--exact", "a"]);
    fx.listening
        .set(vec![socket(902, 41001, BindScope::Loopback)]);
    fx.service
        .on_event(&running_command_of(fx.a, 900, CommandClass::Test));
    assert_eq!(fx.list(fx.a).await, Vec::new());
}

#[tokio::test]
async fn an_e2e_run_is_a_test_run_too() {
    let fx = fixture().await;
    fx.root(fx.a, &[], &[]);
    fx.procs.set(900, 1, None, &["nsh", "test"]);
    fx.procs.set(901, 900, None, &["node", "fixture-server.js"]);
    fx.listening
        .set(vec![socket(901, 41002, BindScope::Loopback)]);
    fx.service
        .on_event(&running_command_of(fx.a, 900, CommandClass::E2e));
    assert_eq!(fx.list(fx.a).await, Vec::new());
}

#[tokio::test]
async fn a_dev_server_run_by_command_is_still_listed() {
    let fx = fixture().await;
    fx.root(fx.a, &[], &[]);
    fx.procs.set(900, 1, None, &["npm", "run", "dev"]);
    fx.procs.set(901, 900, None, &["node", "vite"]);
    fx.listening
        .set(vec![socket(901, 5173, BindScope::Loopback)]);
    fx.service
        .on_event(&running_command_of(fx.a, 900, CommandClass::Server));
    assert_eq!(fx.list(fx.a).await.len(), 1);
}

#[tokio::test]
async fn a_cargo_test_binary_is_skipped_by_its_path_alone() {
    let fx = fixture().await;
    fx.root(fx.a, &[], &["/wt/a"]);
    fx.procs.set(
        500,
        1,
        Some("/wt/a"),
        &[
            "/wt/a/target/debug/build/kas-server-1f/out/it-9e",
            "--exact",
        ],
    );
    fx.procs.set(
        501,
        1,
        Some("/wt/a"),
        &["/wt/a/target/debug/deps/github_suite-0a", "--exact"],
    );
    fx.procs.set(
        502,
        1,
        Some("/wt/a"),
        &["python3", "-m", "http.server", "8765"],
    );
    fx.listening.set(vec![
        socket(500, 41003, BindScope::Loopback),
        socket(501, 41004, BindScope::Loopback),
        socket(502, 8765, BindScope::Loopback),
    ]);
    let ports: Vec<u16> = fx.list(fx.a).await.iter().map(|s| s.port).collect();
    assert_eq!(ports, vec![8765]);
}

#[tokio::test]
async fn only_the_last_five_stopped_servers_are_kept_and_running_ones_come_first() {
    let fx = fixture().await;
    fx.root(fx.a, &[], &["/wt/a"]);
    fx.procs.set(700, 1, Some("/wt/a"), &["node", "main.js"]);
    for k in 1..=7_u32 {
        fx.procs.set(700 + k, 1, Some("/wt/a"), &["node", "x"]);
    }
    // Server k is last seen in scan k-1, so server 7 stopped most recently.
    for scan in 0..=7_u32 {
        let mut open = vec![socket(700, 3000, BindScope::Loopback)];
        open.extend((scan + 1..=7).map(|k| {
            socket(
                700 + k,
                3000 + u16::try_from(k).expect("k"),
                BindScope::Loopback,
            )
        }));
        fx.listening.set(open);
        fx.service.scan().await.expect("scan");
        fx.clock.advance(Duration::from_secs(1));
    }
    let servers = fx.list(fx.a).await;
    let ports: Vec<u16> = servers.iter().map(|server| server.port).collect();
    assert_eq!(ports, vec![3000, 3007, 3006, 3005, 3004, 3003]);
    assert_eq!(servers[0].state, ServerState::Up);
    assert!(servers[1..].iter().all(|s| s.state == ServerState::Stopped));
    let last = fx.changes(fx.a).pop().expect("event");
    assert_eq!(last.len(), 6, "the event carries the capped list");
}
