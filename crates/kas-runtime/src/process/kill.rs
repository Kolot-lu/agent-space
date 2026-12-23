//! Process-tree kill without FFI: Unix process groups + `kill`, Windows `taskkill /T`.
//!
//! Workspace `unsafe_code = forbid` rules out Job Object FFI. Soft-then-hard timing
//! follows [`KILL_TREE_GRACE`] on both platforms.

use crate::RuntimeError;
use std::future::Future;
use std::time::Duration;

/// Maximum wait between a soft kill and a hard kill.
///
/// Unix: SIGTERM then SIGKILL if the process is still alive.
/// Windows: `taskkill /T` then `taskkill /F /T` after the same grace.
pub const KILL_TREE_GRACE: Duration = Duration::from_secs(2);

/// Kills the process tree rooted at `pid`.
///
/// # Errors
/// Returns [`RuntimeError`] when the platform kill helper cannot be started.
pub async fn kill_tree(pid: u32) -> Result<(), RuntimeError> {
    kill_tree_reaping(pid, || {}).await
}

/// Like [`kill_tree`], calling `reap` before every liveness check so a zombie root of ours
/// does not keep the tree "alive" for the whole grace.
pub(crate) async fn kill_tree_reaping<Reap>(pid: u32, reap: Reap) -> Result<(), RuntimeError>
where
    Reap: Fn(),
{
    #[cfg(unix)]
    {
        kill_process_group(pid, reap).await
    }
    #[cfg(windows)]
    {
        kill_process_tree(pid, reap).await
    }
}

async fn soft_then_hard<Alive, Soft, Hard, SoftFut, HardFut, AliveFut>(
    soft: Soft,
    hard: Hard,
    alive: Alive,
) -> Result<(), RuntimeError>
where
    Soft: FnOnce() -> SoftFut,
    Hard: FnOnce() -> HardFut,
    Alive: Fn() -> AliveFut,
    SoftFut: Future<Output = Result<(), RuntimeError>>,
    HardFut: Future<Output = Result<(), RuntimeError>>,
    AliveFut: Future<Output = bool>,
{
    let _ = soft().await;
    let deadline = tokio::time::Instant::now() + KILL_TREE_GRACE;
    while tokio::time::Instant::now() < deadline {
        if !alive().await {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let _ = hard().await;
    Ok(())
}

#[cfg(unix)]
async fn kill_process_group<Reap>(pid: u32, reap: Reap) -> Result<(), RuntimeError>
where
    Reap: Fn(),
{
    soft_then_hard(
        || signal_group(pid, "TERM"),
        || signal_group(pid, "KILL"),
        || async {
            reap();
            group_alive(pid).await
        },
    )
    .await
}

/// Whether any member of process group `pgid` is alive. Checks the group, not the root: a
/// grandchild that ignores SIGTERM must still get SIGKILL after the root exited.
#[cfg(unix)]
async fn group_alive(pgid: u32) -> bool {
    null_status("kill", &group_signal_args("0", pgid))
        .await
        .is_ok_and(|status| status.success())
}

/// Arguments that signal process group `pgid` (`signal` is a name or `0`).
///
/// The `--` is required: procps-ng `kill` (Linux) reads a bare `-<pgid>` after a signal option
/// as another option, fails with exit 1 and signals nothing, which looks like "group gone".
#[cfg(unix)]
fn group_signal_args(signal: &str, pgid: u32) -> [String; 4] {
    [
        "-s".to_owned(),
        signal.to_owned(),
        "--".to_owned(),
        format!("-{pgid}"),
    ]
}

#[cfg(unix)]
async fn signal_group(pid: u32, signal: &str) -> Result<(), RuntimeError> {
    let status = null_status("kill", &group_signal_args(signal, pid))
        .await
        .map_err(|source| RuntimeError::io(format!("kill -s {signal} -- -{pid}"), source))?;
    // Non-zero is fine when the group is already gone or the signal is refused.
    if status.success() || status.code() == Some(1) {
        Ok(())
    } else {
        Err(RuntimeError::message(format!(
            "kill -s {signal} -- -{pid} exited with {status}"
        )))
    }
}

#[cfg(windows)]
async fn kill_process_tree<Reap>(pid: u32, reap: Reap) -> Result<(), RuntimeError>
where
    Reap: Fn(),
{
    soft_then_hard(
        || taskkill(pid, false),
        || taskkill(pid, true),
        || async {
            reap();
            pid_alive(pid).await
        },
    )
    .await
}

#[cfg(windows)]
async fn taskkill(pid: u32, force: bool) -> Result<(), RuntimeError> {
    let mut command = tokio::process::Command::new("taskkill");
    command.args(["/PID", &pid.to_string(), "/T"]);
    if force {
        command.arg("/F");
    }
    let status = command
        .status()
        .await
        .map_err(|source| RuntimeError::io(format!("taskkill pid={pid}"), source))?;
    if status.success() || status.code() == Some(128) || status.code() == Some(1) {
        Ok(())
    } else {
        Err(RuntimeError::message(format!(
            "taskkill pid={pid} exited with {status}"
        )))
    }
}

#[cfg(windows)]
async fn pid_alive(pid: u32) -> bool {
    let output = tokio::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .await;
    match output {
        Ok(output) => {
            let text = String::from_utf8_lossy(&output.stdout);
            text.contains(&pid.to_string())
        }
        Err(_) => false,
    }
}

#[cfg(unix)]
async fn null_status(program: &str, args: &[String]) -> std::io::Result<std::process::ExitStatus> {
    tokio::process::Command::new(program)
        .args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await
}

#[cfg(all(test, unix))]
#[allow(clippy::expect_used)]
mod tests {
    use super::group_signal_args;

    #[test]
    fn group_signal_args_separate_the_negative_pgid_from_options() {
        assert_eq!(
            group_signal_args("KILL", 42),
            ["-s", "KILL", "--", "-42"].map(String::from)
        );
    }

    /// Fails with the bare `kill -0 -<pgid>` form on procps-ng; passes everywhere with `--`.
    #[tokio::test]
    async fn group_alive_sees_a_live_group_then_a_dead_one() {
        let mut command = tokio::process::Command::new("sleep");
        command.arg("600").process_group(0);
        let mut child = command.spawn().expect("spawn");
        let pgid = child.id().expect("pid");
        assert!(super::group_alive(pgid).await);
        super::signal_group(pgid, "KILL").await.expect("signal");
        child.wait().await.expect("reap");
        assert!(!super::group_alive(pgid).await);
    }
}
