//! Integration tests for [`ProcessCommandRunner`] and [`SysinfoMonitor`].

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::{assert_process_tree_gone, fixture_path};
use kas_app::{CommandRunner, RunningProcess, SystemMonitor};
use kas_runtime::{ProcessCommandRunner, SysinfoMonitor};
use std::path::Path;
use std::time::Duration;
use tokio::time::timeout;

#[tokio::test]
async fn spawn_streams_lines_and_exit_codes() {
    let runner = ProcessCommandRunner::new();
    let cwd = std::env::temp_dir();

    let zero = spawn_shell(&runner, &cwd, "echo hello && exit 0")
        .await
        .expect("spawn exit 0");
    let line = timeout(Duration::from_secs(5), zero.next_line())
        .await
        .expect("line timed out")
        .expect("stdout closed");
    assert!(line.contains("hello"), "unexpected line: {line}");
    assert_eq!(
        timeout(Duration::from_secs(5), zero.wait())
            .await
            .expect("wait timed out")
            .expect("wait failed"),
        0
    );

    let nonzero = spawn_shell(&runner, &cwd, "exit 7")
        .await
        .expect("spawn exit 7");
    while nonzero.next_line().await.is_some() {}
    assert_eq!(
        timeout(Duration::from_secs(5), nonzero.wait())
            .await
            .expect("wait timed out")
            .expect("wait failed"),
        7
    );
}

#[tokio::test]
async fn kill_tree_reaps_forked_children_and_is_idempotent() {
    let runner = ProcessCommandRunner::new();
    let fixture = fixture_path("fork_child");
    let cwd = fixture.parent().expect("fixture parent").to_path_buf();
    let child = spawn_fixture(&runner, &fixture, &cwd)
        .await
        .expect("spawn fork fixture");
    let pid = child.pid().expect("pid");

    let line = timeout(Duration::from_secs(5), child.next_line())
        .await
        .expect("ready timed out")
        .expect("ready line");
    assert_eq!(line, "ready");

    let rss = child.tree_rss_bytes();
    assert!(
        rss.is_some_and(|bytes| bytes > 0),
        "expected tree_rss_bytes > 0, got {rss:?}"
    );

    child.kill_tree().await.expect("kill_tree");
    child.kill_tree().await.expect("kill_tree again");
    let _ = timeout(Duration::from_secs(5), child.wait())
        .await
        .expect("wait timed out")
        .expect("wait failed");

    assert_process_tree_gone(pid);
}

#[test]
fn sysinfo_monitor_samples_twice() {
    let monitor = SysinfoMonitor::new().expect("SysinfoMonitor::new");
    let first = monitor.sample();
    assert!(first.ram_total_bytes > 0);
    assert!(first.ram_used_percent <= 100);
    assert!(first.swap_used_percent <= 100);
    assert!(first.cpu_percent <= 100);
    std::thread::sleep(Duration::from_millis(200));
    let second = monitor.sample();
    assert!(second.ram_total_bytes > 0);
    assert!(second.ram_used_percent <= 100);
    assert!(second.swap_used_percent <= 100);
    assert!(second.cpu_percent <= 100);
}

async fn spawn_shell(
    runner: &ProcessCommandRunner,
    cwd: &Path,
    script: &str,
) -> kas_app::AppResult<Box<dyn RunningProcess>> {
    #[cfg(unix)]
    {
        runner
            .spawn(&["sh".into(), "-c".into(), script.into()], cwd, &[])
            .await
    }
    #[cfg(windows)]
    {
        runner
            .spawn(
                &[
                    "cmd.exe".into(),
                    "/C".into(),
                    script.replace("exit 7", "exit /b 7").into(),
                ],
                cwd,
                &[],
            )
            .await
    }
}

async fn spawn_fixture(
    runner: &ProcessCommandRunner,
    fixture: &Path,
    cwd: &Path,
) -> kas_app::AppResult<Box<dyn RunningProcess>> {
    #[cfg(unix)]
    {
        runner
            .spawn(
                &["sh".into(), fixture.to_string_lossy().into_owned()],
                cwd,
                &[],
            )
            .await
    }
    #[cfg(windows)]
    {
        runner
            .spawn(
                &[
                    "cmd.exe".into(),
                    "/C".into(),
                    fixture.to_str().expect("utf8 path").to_owned(),
                ],
                cwd,
                &[],
            )
            .await
    }
}
