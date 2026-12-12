//! Integration tests for [`as_runtime::ProcessRunner`].

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use as_runtime::{ProcessLine, ProcessRunner, StdioKind};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::time::timeout;

#[tokio::test]
async fn process_runner_streams_and_kill() {
    let runner = ProcessRunner::new();
    let fixture = fixture_script();
    let cwd = fixture.parent().expect("fixture has parent").to_path_buf();

    let mut child = spawn_fixture(&runner, &fixture, &cwd)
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

    assert!(
        !process_alive(child.pid()),
        "process {} still alive after kill_tree",
        child.pid()
    );
}

async fn spawn_fixture(
    runner: &ProcessRunner,
    fixture: &Path,
    cwd: &Path,
) -> Result<as_runtime::ChildHandle, as_runtime::RuntimeError> {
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

fn fixture_script() -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    #[cfg(unix)]
    path.push("fake_child.sh");
    #[cfg(windows)]
    path.push("fake_child.cmd");
    path
}

#[cfg(unix)]
fn process_alive(pid: u32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(windows)]
fn process_alive(pid: u32) -> bool {
    std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .map(|output| {
            let text = String::from_utf8_lossy(&output.stdout);
            text.contains(&pid.to_string())
        })
        .unwrap_or(false)
}
