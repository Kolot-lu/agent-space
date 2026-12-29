//! `kas serve --started-by app`: start the daemon in its own process group and return once it
//! listens, so the app that started it can exit (or be torn down) without taking it along.

use super::port_probe::listening;
use anyhow::{Context, bail};
use kas_runtime::{DetachedSpec, spawn_detached};
use std::ffi::OsString;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Flag the background copy gets, so it serves instead of starting another copy.
const DETACHED_FLAG: &str = "--detached";
/// How long the launcher waits for the background copy to listen.
const READY_TIMEOUT: Duration = Duration::from_secs(30);

/// The background daemon's log file inside the data dir.
#[must_use]
pub fn background_log(data_dir: &Path) -> PathBuf {
    data_dir.join("logs").join("daemon.log")
}

/// Starts this binary again with the same arguments plus the detached flag, outside this
/// process group, with output appended to [`background_log`]. Returns once the copy accepts
/// connections on `bind` (at once for port 0).
///
/// # Errors
/// Fails when something already listens on `bind` (nothing is started then), or when the copy
/// cannot start, exits during start, or does not listen in time.
pub async fn launch(data_dir: &Path, bind: SocketAddr) -> anyhow::Result<()> {
    let target = probe_address(bind);
    if bind.port() != 0 && listening(target).await {
        bail!(
            "{bind} is already in use: another KAS daemon or program listens there (`kas stop` stops a KAS daemon)"
        );
    }
    let exe = std::env::current_exe().context("find the running executable")?;
    let mut args: Vec<OsString> = std::env::args_os().skip(1).collect();
    args.push(DETACHED_FLAG.into());
    #[cfg(unix)]
    let env = tool_env(&mut args).await;
    // Windows apps get the user's PATH from the system.
    #[cfg(not(unix))]
    let env: Vec<(&'static str, String)> = Vec::new();
    let envs: Vec<(&str, &str)> = env
        .iter()
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    let log = background_log(data_dir);
    let spec = DetachedSpec {
        args: &args,
        envs: &envs,
        log: Some(&log),
    };
    let mut child = spawn_detached(&exe, &spec).context("start the background daemon")?;
    let pid = child.id();
    if bind.port() != 0 {
        wait_until_listening(&mut child, target, &log).await?;
    }
    println!(
        "kas serve: running in the background (pid {pid}); log: {}",
        log.display()
    );
    Ok(())
}

/// The environment the background daemon adds: an app opened from Finder, the Dock or a desktop
/// launcher has only the system's short PATH, and may start programs without `USER`, `LOGNAME`
/// or `SHELL`. A PATH failure is passed on so that it lands in the daemon's log.
///
/// Empty when started from a terminal: its environment is the user's own, and an interactive
/// shell in the background of that terminal would only be stopped by it.
#[cfg(unix)]
async fn tool_env(args: &mut Vec<OsString>) -> Vec<(&'static str, String)> {
    if std::fs::File::open("/dev/tty").is_ok() {
        return Vec::new();
    }
    let missing = |key: &str| std::env::var_os(key).is_none_or(|value| value.is_empty());
    let mut env = Vec::new();
    if (missing("USER") || missing("LOGNAME"))
        && let Some(name) = kas_runtime::account_name(kas_runtime::LOGIN_PATH_TIMEOUT).await
    {
        for key in ["USER", "LOGNAME"] {
            if missing(key) {
                env.push((key, name.clone()));
            }
        }
    }
    let current = std::env::var_os("PATH");
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let found = kas_runtime::login_path(
        std::env::var_os("SHELL").map(PathBuf::from),
        current.as_deref(),
        home.as_deref(),
        kas_runtime::LOGIN_PATH_TIMEOUT,
    )
    .await;
    if let Some(warning) = found.warning {
        args.extend(["--path-note".into(), warning.into()]);
    }
    if missing("SHELL")
        && let Some(shell) = found
            .shell
            .and_then(|shell| shell.into_os_string().into_string().ok())
    {
        env.push(("SHELL", shell));
    }
    if let Ok(path) = found.path.into_string() {
        env.push(("PATH", path));
    }
    env
}

async fn wait_until_listening(
    child: &mut std::process::Child,
    target: SocketAddr,
    log: &Path,
) -> anyhow::Result<()> {
    let deadline = tokio::time::Instant::now() + READY_TIMEOUT;
    while tokio::time::Instant::now() < deadline {
        if let Some(status) = child.try_wait().context("watch the background daemon")? {
            bail!(
                "the background daemon exited during start ({status}); see {}",
                log.display()
            );
        }
        if listening(target).await {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    bail!(
        "the background daemon did not listen on {target} within {}s; see {}",
        READY_TIMEOUT.as_secs(),
        log.display()
    )
}

/// Where to look for the listener: an unspecified bind address is reached over loopback.
fn probe_address(bind: SocketAddr) -> SocketAddr {
    if bind.ip().is_unspecified() {
        SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), bind.port())
    } else {
        bind
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unspecified_bind_is_probed_on_loopback() {
        let any: SocketAddr = "0.0.0.0:7420".parse().expect("addr");
        assert_eq!(probe_address(any), "127.0.0.1:7420".parse().expect("addr"));
        let local: SocketAddr = "127.0.0.1:9000".parse().expect("addr");
        assert_eq!(probe_address(local), local);
    }

    #[tokio::test]
    async fn a_taken_port_is_refused_before_anything_starts() {
        let taken = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let addr = taken.local_addr().expect("addr");
        let data = Path::new("never-created");
        let error = launch(data, addr).await.expect_err("port is taken");
        assert!(error.to_string().contains("already in use"), "{error:#}");
        assert!(!background_log(data).exists());
    }

    #[test]
    fn log_lives_under_logs() {
        let log = background_log(Path::new("data"));
        assert_eq!(log, Path::new("data").join("logs").join("daemon.log"));
    }
}
