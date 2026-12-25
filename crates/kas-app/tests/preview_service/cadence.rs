//! Scan cadence: 3 s while watched or a command runs, else 15 s.

use crate::support::{finished_command, fixture, queued_command, running_command, socket};
use kas_app::{IDLE_INTERVAL, WATCHED_INTERVAL};
use kas_domain::BindScope;
use std::time::Duration;

#[test]
fn the_intervals_are_three_and_fifteen_seconds() {
    assert_eq!(WATCHED_INTERVAL, Duration::from_secs(3));
    assert_eq!(IDLE_INTERVAL, Duration::from_secs(15));
}

#[tokio::test]
async fn watching_speeds_the_scan_up() {
    let fx = fixture().await;
    assert_eq!(fx.service.interval(), IDLE_INTERVAL);
    fx.service.watch(1, fx.a, true);
    fx.service.watch(2, fx.a, true);
    assert_eq!(fx.service.interval(), WATCHED_INTERVAL);
    fx.service.watch(1, fx.a, false);
    assert_eq!(
        fx.service.interval(),
        WATCHED_INTERVAL,
        "client 2 still watches"
    );
    fx.service.drop_client(2);
    assert_eq!(fx.service.interval(), IDLE_INTERVAL);
}

#[tokio::test]
async fn a_running_command_speeds_the_scan_up() {
    let fx = fixture().await;
    assert!(!fx.service.on_event(&queued_command(fx.a)));
    assert_eq!(fx.service.interval(), IDLE_INTERVAL);
    assert!(
        fx.service.on_event(&running_command(fx.a, 900)),
        "start asks for a rescan"
    );
    assert_eq!(fx.service.interval(), WATCHED_INTERVAL);
    assert!(
        !fx.service.on_event(&running_command(fx.a, 900)),
        "not a new start"
    );
    fx.service.on_event(&finished_command(fx.a));
    assert_eq!(fx.service.interval(), IDLE_INTERVAL);
}

#[tokio::test]
async fn the_loop_scans_at_once_and_again_when_a_watch_starts() {
    let fx = fixture().await;
    fx.root(fx.a, &[], &["/wt/a"]);
    fx.procs.set(10, 1, Some("/wt/a"), &["node", "x"]);
    fx.listening
        .set(vec![socket(10, 3000, BindScope::Loopback)]);
    let service = std::sync::Arc::clone(&fx.service);
    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
    let handle = tokio::spawn(async move {
        service
            .run(async {
                let _ = stop_rx.await;
            })
            .await;
    });
    wait_for(|| fx.changes(fx.a).len() == 1).await;
    // Idle period is 15 s: only the watch wake-up can explain a second scan this soon.
    fx.listening.set(vec![]);
    fx.service.watch(1, fx.a, true);
    wait_for(|| fx.changes(fx.a).len() == 2).await;
    let _ = stop_tx.send(());
    handle.await.expect("loop ends");
}

async fn wait_for(done: impl Fn() -> bool) {
    for _ in 0..200 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(done(), "condition not reached in 2 s");
}

#[tokio::test]
async fn the_process_table_is_read_only_when_a_socket_needs_an_owner() {
    let fx = fixture().await;
    fx.root(fx.a, &[], &["/wt/a"]);
    fx.procs.set(10, 1, Some("/wt/a"), &["node", "x"]);
    fx.service.scan().await.expect("no sockets");
    fx.listening
        .set(vec![socket(10, 7420, BindScope::Loopback)]);
    fx.service.scan().await.expect("only an excluded socket");
    assert_eq!(fx.procs.refreshes(), 0);
    fx.listening
        .set(vec![socket(10, 3000, BindScope::Loopback)]);
    fx.service.scan().await.expect("a dev server");
    assert_eq!(fx.procs.refreshes(), 1);
}
