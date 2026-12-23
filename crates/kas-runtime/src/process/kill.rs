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
        || signal_group(pid, "-TERM"),
        || signal_group(pid, "-KILL"),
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
    null_status("kill", &["-0", &format!("-{pgid}")])
        .await
        .is_ok_and(|status| status.success())
}

#[cfg(unix)]
async fn signal_group(pid: u32, signal: &str) -> Result<(), RuntimeError> {
    let status = null_status("kill", &[signal, &format!("-{pid}")])
        .await
        .map_err(|source| RuntimeError::io(format!("kill {signal} -{pid}"), source))?;
    // Non-zero is fine when the group is already gone or the signal is refused.
    if status.success() || status.code() == Some(1) {
        Ok(())
    } else {
        Err(RuntimeError::message(format!(
            "kill {signal} -{pid} exited with {status}"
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
async fn null_status(program: &str, args: &[&str]) -> std::io::Result<std::process::ExitStatus> {
    tokio::process::Command::new(program)
        .args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await
}
