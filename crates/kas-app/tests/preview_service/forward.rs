//! The forwarding allow-list on fakes.

use super::support::{Fx, fixture, socket};
use kas_domain::BindScope;

/// A fixture whose agent started one server per `(port, argv)` entry.
async fn serving(servers: &[(u16, &[&str])]) -> Fx {
    let fx = fixture().await;
    fx.procs.set(100, 1, None, &["agent"]);
    fx.root(fx.a, &[100], &[]);
    let mut sockets = Vec::new();
    for (index, (port, argv)) in servers.iter().enumerate() {
        let pid = 300 + u32::try_from(index).unwrap();
        fx.procs.set(pid, 100, None, argv);
        sockets.push(socket(pid, *port, BindScope::Loopback));
    }
    fx.listening.set(sockets);
    fx
}

#[tokio::test]
async fn a_listed_live_server_is_forwardable() {
    let fx = serving(&[
        (5173, &["node", "vite"]),
        (8000, &["python3", "-m", "http.server"]),
    ])
    .await;
    assert!(fx.service.forwardable(5173).await.unwrap());
    assert!(fx.service.forwardable(8000).await.unwrap());
}

#[tokio::test]
async fn unlisted_ports_are_not_forwardable() {
    let fx = serving(&[]).await;
    assert!(!fx.service.forwardable(5173).await.unwrap());
}

#[tokio::test]
async fn a_server_that_started_since_the_last_scan_is_found_on_demand() {
    let fx = serving(&[]).await;
    assert!(!fx.service.forwardable(5173).await.unwrap());
    fx.procs.set(300, 100, None, &["node", "vite"]);
    fx.listening
        .set(vec![socket(300, 5173, BindScope::Loopback)]);
    assert!(fx.service.forwardable(5173).await.unwrap());
}

#[tokio::test]
async fn a_stopped_server_is_not_forwardable() {
    let fx = serving(&[(5173, &["node", "vite"])]).await;
    assert!(fx.service.forwardable(5173).await.unwrap());
    fx.listening.set(Vec::new());
    fx.service.scan().await.unwrap();
    assert!(!fx.service.forwardable(5173).await.unwrap());
}

#[tokio::test]
async fn databases_privileged_and_daemon_ports_are_never_forwardable() {
    let fx = serving(&[
        (5432, &["postgres", "-p", "5432"]),
        (80, &["node", "a"]),
        (1023, &["node", "b"]),
        (7420, &["node", "c"]),
        (7430, &["node", "d"]),
        (7777, &["node", "e"]),
    ])
    .await;
    for port in [5432, 80, 1023, 7420, 7430, 7777] {
        assert!(!fx.service.forwardable(port).await.unwrap(), "{port}");
    }
}
