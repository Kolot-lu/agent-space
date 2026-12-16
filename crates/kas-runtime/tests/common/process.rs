//! Process-fixture paths and kill-tree assertions shared by runner tests.

use std::path::PathBuf;
use std::time::Duration;

/// Path to `tests/fixtures/{stem}.sh` (Unix) or `{stem}.cmd` (Windows).
#[allow(dead_code)] // not every test binary that `mod common` uses every helper
pub(crate) fn fixture_path(stem: &str) -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    #[cfg(unix)]
    path.push(format!("{stem}.sh"));
    #[cfg(windows)]
    path.push(format!("{stem}.cmd"));
    path
}

/// Whether `pid` is still alive according to the platform.
#[allow(dead_code)] // re-exported for callers; also used by `assert_process_tree_gone`
pub(crate) fn process_alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }
    #[cfg(windows)]
    {
        std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .is_ok_and(|output| {
                let text = String::from_utf8_lossy(&output.stdout);
                text.contains(&pid.to_string())
            })
    }
}

/// Asserts the root pid is gone and (on Unix) has no remaining children.
#[allow(dead_code)] // not every test binary that `mod common` uses every helper
pub(crate) fn assert_process_tree_gone(root_pid: u32) {
    assert!(
        !process_alive(root_pid),
        "process {root_pid} still alive after kill_tree"
    );
    #[cfg(unix)]
    {
        // Give the OS a moment after kill_tree's grace window.
        std::thread::sleep(Duration::from_millis(100));
        let output = std::process::Command::new("pgrep")
            .args(["-P", &root_pid.to_string()])
            .output()
            .expect("pgrep");
        assert!(
            output.stdout.is_empty(),
            "children of {root_pid} still alive: {}",
            String::from_utf8_lossy(&output.stdout)
        );
    }
}
