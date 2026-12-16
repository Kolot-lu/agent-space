//! Integration tests for [`kas_runtime::ProcessRunner`].

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::{assert_process_tree_gone, fixture_path};
use kas_runtime::{ProcessLine, ProcessRunner, StdioKind};
use std::path::Path;
use std::time::Duration;
use tokio::time::timeout;

#[tokio::test]
async fn process_runner_streams_and_kill() {
    let runner = ProcessRunner::new();
    let fixture = fixture_path("fake_child");
    let cwd = fixture.parent().expect("fixture has parent").to_path_buf();

    let child = spawn_fixture(&runner, &fixture, &cwd)
        .await
        .expect("spawn fixture");

    let line = timeout(Duration::from_secs(5), child.next_line())
        .await
        .expect("ready line timed out")
        .expect("stdout closed before ready");
    assert_eq!(
        line,
        ProcessLine {
            stream: StdioKind::Stdout,
            text: "ready".into(),
        }
    );

    child.kill_tree().await.expect("kill_tree");
    let code = timeout(Duration::from_secs(5), child.wait())
        .await
        .expect("wait timed out")
        .expect("wait failed");
    // Unix signal death yields None; Windows Job terminate yields Some.
    let _ = code;

    assert_process_tree_gone(child.pid());
}

async fn spawn_fixture(
    runner: &ProcessRunner,
    fixture: &Path,
    cwd: &Path,
) -> Result<kas_runtime::ChildHandle, kas_runtime::RuntimeError> {
    #[cfg(unix)]
    {
        runner.spawn("sh", &[fixture.as_os_str()], cwd, &[]).await
    }
    #[cfg(windows)]
    {
        runner
            .spawn(
                "cmd.exe",
                &["/C", fixture.to_str().expect("utf8 path")],
                cwd,
                &[],
            )
            .await
    }
}
