//! Integration tests for [`kas_runtime::ProcessTreeSpawner`] (stdin pipe, line stream, tree kill).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::{fixture_path, process_alive};
#[cfg(unix)]
use kas_app::PipedProcess;
use kas_app::{ProcessSpawner, ProcessSpec, RunningProcess};
use kas_runtime::ProcessTreeSpawner;
#[cfg(unix)]
use std::sync::Arc;
use std::time::Duration;
use tokio::time::timeout;

const STEP: Duration = Duration::from_secs(5);

#[cfg(unix)]
fn sh(script: &str) -> ProcessSpec {
    ProcessSpec::new("sh", std::env::temp_dir()).args(["-c", script])
}

#[cfg(unix)]
async fn line(process: &Arc<dyn PipedProcess>) -> Option<String> {
    timeout(STEP, process.next_line())
        .await
        .expect("line timed out")
}

/// Spawns `sh` with a sleeping grandchild; returns the process and the grandchild pid.
#[cfg(unix)]
async fn with_grandchild(spawner: &ProcessTreeSpawner) -> (Arc<dyn PipedProcess>, u32) {
    let process = spawner
        .spawn(sh("sleep 600 & echo $!; wait"))
        .await
        .expect("spawn");
    let pid = line(&process)
        .await
        .expect("pid line")
        .parse()
        .expect("pid");
    (process, pid)
}

/// Polls until `pid` is gone (an orphan is reaped by init shortly after it dies).
async fn assert_gone(pid: u32) {
    let deadline = tokio::time::Instant::now() + STEP;
    while process_alive(pid) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "process {pid} still alive"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[cfg(unix)]
#[tokio::test]
async fn kill_tree_kills_grandchild() {
    let spawner = ProcessTreeSpawner::new();
    let (process, grandchild) = with_grandchild(&spawner).await;
    assert!(process_alive(grandchild));
    process.kill_tree().await.expect("kill_tree");
    assert_gone(grandchild).await;
    assert_gone(process.pid().expect("pid")).await;
    process.kill_tree().await.expect("idempotent");
}

#[cfg(unix)]
#[tokio::test]
async fn kill_tree_after_root_exit_escalates_for_term_ignoring_grandchild() {
    let spawner = ProcessTreeSpawner::new();
    let process = spawner
        .spawn(sh("(trap '' TERM; exec sleep 600) & echo $!"))
        .await
        .expect("spawn");
    let grandchild: u32 = line(&process)
        .await
        .expect("pid line")
        .parse()
        .expect("pid");
    assert_eq!(
        timeout(STEP, process.wait())
            .await
            .expect("wait")
            .expect("code"),
        0
    );
    assert!(
        process_alive(grandchild),
        "grandchild must outlive the root"
    );
    process.kill_tree().await.expect("kill_tree");
    assert_gone(grandchild).await;
}

#[cfg(unix)]
#[tokio::test]
async fn stdin_round_trip_and_eof() {
    let spawner = ProcessTreeSpawner::new();
    let process = spawner
        .spawn(ProcessSpec::new("cat", std::env::temp_dir()).piped_stdin())
        .await
        .expect("spawn");
    process.write_stdin(b"hello\n").await.expect("write");
    assert_eq!(line(&process).await.as_deref(), Some("hello"));
    process.close_stdin().await.expect("close");
    assert_eq!(line(&process).await, None);
    assert_eq!(
        timeout(STEP, process.wait())
            .await
            .expect("wait")
            .expect("code"),
        0
    );
    assert!(process.write_stdin(b"late\n").await.is_err());
}

#[cfg(unix)]
#[tokio::test]
async fn null_stdin_rejects_writes() {
    let spawner = ProcessTreeSpawner::new();
    let process = spawner.spawn(sh("exit 0")).await.expect("spawn");
    assert!(process.write_stdin(b"x").await.is_err());
    process.close_stdin().await.expect("close is a no-op");
    let _ = timeout(STEP, process.wait()).await.expect("wait");
}

#[cfg(unix)]
#[tokio::test]
async fn invalid_utf8_is_replaced_and_stream_continues() {
    let spawner = ProcessTreeSpawner::new();
    let process = spawner
        .spawn(sh(r"printf '\377ok\r\nnext\n'"))
        .await
        .expect("spawn");
    assert_eq!(line(&process).await.as_deref(), Some("\u{FFFD}ok"));
    assert_eq!(line(&process).await.as_deref(), Some("next"));
    assert_eq!(line(&process).await, None);
}

#[cfg(unix)]
#[tokio::test]
async fn output_mode_selects_streams() {
    let spawner = ProcessTreeSpawner::new();
    let script = "echo err >&2; echo out";
    let stdout_only = spawner.output(sh(script), STEP).await.expect("stdout only");
    assert_eq!(stdout_only.text, "out");
    let merged = spawner
        .output(sh(script).merged_output(), STEP)
        .await
        .expect("merged");
    assert!(
        merged.text.contains("err") && merged.text.contains("out"),
        "{merged:?}"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn wait_maps_signal_death_to_128_plus_signal() {
    let spawner = ProcessTreeSpawner::new();
    let process = spawner.spawn(sh("kill -9 $$")).await.expect("spawn");
    assert_eq!(
        timeout(STEP, process.wait())
            .await
            .expect("wait")
            .expect("code"),
        137
    );
    process
        .kill_tree()
        .await
        .expect("kill after reap is harmless");
}

#[cfg(unix)]
#[tokio::test]
async fn output_times_out_and_kills_the_tree() {
    let spawner = ProcessTreeSpawner::new();
    let started = tokio::time::Instant::now();
    let err = spawner
        .output(sh("echo $$; exec sleep 600"), Duration::from_millis(300))
        .await
        .expect_err("timeout");
    assert!(err.to_string().contains("timed out"), "{err}");
    assert!(started.elapsed() < STEP);
    assert_eq!(spawner.live_count(), 0);
}

#[cfg(unix)]
#[tokio::test]
async fn kill_all_kills_live_trees_only() {
    let spawner = ProcessTreeSpawner::new();
    let (_first, a) = with_grandchild(&spawner).await;
    let (_second, b) = with_grandchild(&spawner).await;
    let finished = spawner.spawn(sh("exit 0")).await.expect("spawn");
    let _ = timeout(STEP, finished.wait()).await.expect("wait");
    drop(finished);
    assert_eq!(spawner.live_count(), 2);
    spawner.clone().kill_all().await;
    assert_gone(a).await;
    assert_gone(b).await;
}

#[cfg(unix)]
#[tokio::test]
async fn dropping_an_unreaped_handle_kills_the_tree() {
    let spawner = ProcessTreeSpawner::new();
    let (process, grandchild) = with_grandchild(&spawner).await;
    drop(process);
    assert_gone(grandchild).await;
}

#[cfg(windows)]
#[tokio::test]
async fn windows_kill_tree_stops_the_root() {
    let spawner = ProcessTreeSpawner::new();
    let process = spawner
        .spawn(
            ProcessSpec::new("cmd.exe", std::env::temp_dir())
                .args(["/C", "ping -n 600 127.0.0.1 > NUL"]),
        )
        .await
        .expect("spawn");
    let pid = process.pid().expect("pid");
    process.kill_tree().await.expect("kill_tree");
    let _ = timeout(STEP, process.wait()).await.expect("wait");
    assert_gone(pid).await;
}

/// `tests/fixtures/stdin_eof`: prints `ready`, reads stdin to EOF, then writes `marker`.
fn stdin_eof(marker: &std::path::Path) -> ProcessSpec {
    let fixture = fixture_path("stdin_eof").display().to_string();
    let marker = marker.display().to_string();
    let spec = if cfg!(windows) {
        ProcessSpec::new("cmd.exe", std::env::temp_dir()).args(["/C".to_owned(), fixture, marker])
    } else {
        ProcessSpec::new("sh", std::env::temp_dir()).args([fixture, marker])
    };
    spec.piped_stdin()
}

/// A handle that outlives its runtime (kept by a reference cycle elsewhere) must not keep the
/// child's stdin open. On Windows the runtime drop then waits on the child's pipe reads, so it
/// runs on its own thread with a deadline instead of hanging the test.
#[test]
fn stdin_closes_when_the_runtime_drops_a_leaked_handle() {
    let dir = tempfile::tempdir().expect("tempdir");
    let marker = dir.path().join("eof");
    let spec = stdin_eof(&marker);
    let (dropped_tx, dropped_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        let process = runtime.block_on(async {
            let process = ProcessTreeSpawner::new().spawn(spec).await.expect("spawn");
            let ready = timeout(STEP, process.next_line())
                .await
                .expect("ready line");
            assert_eq!(ready.as_deref(), Some("ready"));
            process
        });
        let _leaked = Box::leak(Box::new(process));
        drop(runtime);
        let _ = dropped_tx.send(());
    });
    dropped_rx
        .recv_timeout(STEP)
        .expect("runtime thread failed, or its drop hung on the child's open stdin");
    let deadline = std::time::Instant::now() + STEP;
    while !marker.exists() {
        assert!(
            std::time::Instant::now() < deadline,
            "child never read EOF on stdin"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}
