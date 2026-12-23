//! Test hook for process-tree kill tests.
//!
//! When `FAKE_ACP_SLEEPER_PID_FILE` is set, the fake agent starts a grandchild that ignores
//! SIGTERM and sleeps, and writes the grandchild's pid to that file. Only the host's tree
//! kill (SIGTERM, then SIGKILL to the process group) can stop it. Unix only.

/// Env var naming the file that receives the sleeper pid.
const PID_FILE_ENV: &str = "FAKE_ACP_SLEEPER_PID_FILE";

/// Starts the sleeper when requested; a failure only means the test sees no pid file.
pub(crate) fn start_if_requested() {
    let Some(path) = std::env::var_os(PID_FILE_ENV) else {
        return;
    };
    let spawned = std::process::Command::new("sh")
        .args(["-c", "trap '' TERM; exec sleep 600"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    let Ok(mut child) = spawned else {
        return;
    };
    let _ = std::fs::write(path, child.id().to_string());
    // Reap the sleeper if it dies while the fake agent still runs.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
}
