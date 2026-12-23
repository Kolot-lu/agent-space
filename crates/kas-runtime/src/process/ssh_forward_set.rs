//! More port forwards on a device that is already reached over ssh.
//!
//! On macOS and Linux the device tunnel is a multiplexing master and each extra forward is a
//! short-lived `ssh -O forward` against its control socket. Windows has no multiplexing, so each
//! extra forward is its own `ssh -N -L` process, killed here when the forward closes.

use super::runner::{ProcessRunner, StdioKind};
use super::ssh_forward::{SshForward, SshForwardSpec};
use crate::RuntimeError;
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

const CONTROL_TIMEOUT: Duration = Duration::from_secs(15);
const STDERR_TAIL: usize = 3;
/// Longest unix socket path macOS accepts (104 bytes including the terminator).
const SOCKET_PATH_LIMIT: usize = 103;
/// `%C` expands to a 40 character hash.
const HASH_LEN: usize = 40;
/// ssh binds `<path>.<16 random characters>` first and renames it.
const BIND_SUFFIX_LEN: usize = 17;
const SOCKET_PREFIX: &str = "cm-";

/// Builds the `ControlPath` template for a master tunnel, short enough for a unix socket.
///
/// Uses `<dir>/cm-%C` when that fits, otherwise a short private directory under `/tmp` named
/// after a hash of `dir`. Returns `None` on Windows, which has no multiplexing.
///
/// # Errors
/// Fails when the directory cannot be created.
pub fn control_path_template(dir: &Path) -> Result<Option<String>, RuntimeError> {
    if cfg!(windows) {
        return Ok(None);
    }
    let fits = |base: &str| {
        base.len() + 1 + SOCKET_PREFIX.len() + HASH_LEN + BIND_SUFFIX_LEN <= SOCKET_PATH_LIMIT
    };
    let mut chosen = dir.to_path_buf();
    if !fits(&chosen.to_string_lossy()) {
        chosen = Path::new("/tmp").join(format!("kas-cm-{:08x}", fnv1a(&dir.to_string_lossy())));
    }
    create_private_dir(&chosen)?;
    let base = chosen.to_string_lossy();
    if !fits(&base) {
        return Err(RuntimeError::message(
            "no short enough place for the ssh control socket",
        ));
    }
    Ok(Some(format!("{base}/{SOCKET_PREFIX}%C")))
}

fn fnv1a(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

fn create_private_dir(path: &Path) -> Result<(), RuntimeError> {
    let io = |source| RuntimeError::io("prepare the ssh control directory", source);
    std::fs::create_dir_all(path).map_err(io)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).map_err(io)?;
    }
    Ok(())
}

/// The argv of `ssh -O <operation>` for one forward against the master's control socket.
fn control_args(
    spec: &SshForwardSpec,
    operation: &str,
    local_port: u16,
    remote_port: u16,
) -> Result<Vec<String>, RuntimeError> {
    let control = spec
        .control_path
        .as_deref()
        .ok_or_else(|| RuntimeError::message("the tunnel has no control socket"))?;
    // Reuse the target check of the tunnel argv.
    spec.args(local_port)?;
    let mut args: Vec<String> = vec![
        "-O".into(),
        operation.into(),
        "-L".into(),
        format!("127.0.0.1:{local_port}:127.0.0.1:{remote_port}"),
        "-S".into(),
        control.into(),
        "-o".into(),
        "BatchMode=yes".into(),
    ];
    if let Some(port) = spec.port {
        args.extend(["-p".into(), port.to_string()]);
    }
    args.push(spec.target.clone());
    Ok(args)
}

/// Adds and removes forwards on one device's ssh connection.
#[derive(Clone)]
pub struct SshForwardSet {
    inner: Arc<Inner>,
}

struct Inner {
    program: OsString,
    spec: SshForwardSpec,
    multiplexed: bool,
    own_processes: Mutex<HashMap<(u16, u16), SshForward>>,
}

impl SshForwardSet {
    /// A set for the device in `spec`. `spec.control_path` must be the template the device tunnel
    /// was started with; without it (or on Windows) every forward gets its own process.
    #[must_use]
    pub fn new(spec: SshForwardSpec) -> Self {
        Self::with_program("ssh", spec)
    }

    /// Like [`SshForwardSet::new`] with another ssh binary (a stand-in in tests).
    #[must_use]
    pub fn with_program(program: impl Into<OsString>, spec: SshForwardSpec) -> Self {
        let multiplexed = spec.control_path.is_some() && !cfg!(windows);
        Self {
            inner: Arc::new(Inner {
                program: program.into(),
                spec,
                multiplexed,
                own_processes: Mutex::new(HashMap::new()),
            }),
        }
    }

    /// Starts forwarding `127.0.0.1:<local_port>` to the remote loopback `<remote_port>`.
    ///
    /// # Errors
    /// Fails when ssh refuses the forward; the message carries its last stderr lines.
    pub async fn add(&self, local_port: u16, remote_port: u16) -> Result<(), RuntimeError> {
        let inner = &self.inner;
        if inner.multiplexed {
            let args = control_args(&inner.spec, "forward", local_port, remote_port)?;
            return inner.run_control(&args).await;
        }
        let spec = SshForwardSpec {
            remote_port,
            control_path: None,
            ..inner.spec.clone()
        };
        let forward = SshForward::open_on(&inner.program, &spec, local_port).await?;
        inner.held().insert((local_port, remote_port), forward);
        Ok(())
    }

    /// Stops a forward started with [`SshForwardSet::add`]. Fire and forget: it needs a running
    /// tokio runtime for the ssh call and does nothing without one.
    pub fn cancel(&self, local_port: u16, remote_port: u16) {
        let inner = Arc::clone(&self.inner);
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        runtime.spawn(async move {
            if inner.multiplexed {
                if let Ok(args) = control_args(&inner.spec, "cancel", local_port, remote_port) {
                    let _ = inner.run_control(&args).await;
                }
            } else {
                let forward = inner.held().remove(&(local_port, remote_port));
                if let Some(forward) = forward {
                    forward.close().await;
                }
            }
        });
    }
}

impl Inner {
    fn held(&self) -> std::sync::MutexGuard<'_, HashMap<(u16, u16), SshForward>> {
        self.own_processes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    async fn run_control(&self, args: &[String]) -> Result<(), RuntimeError> {
        let child = ProcessRunner::new()
            .spawn(&self.program, args, &std::env::temp_dir(), &[])
            .await?;
        let Ok(code) = tokio::time::timeout(CONTROL_TIMEOUT, child.wait()).await else {
            let _ = child.kill_tree().await;
            return Err(RuntimeError::message("ssh did not answer in time"));
        };
        let code = code?;
        if code == Some(0) {
            return Ok(());
        }
        let mut tail: Vec<String> = Vec::new();
        while let Some(line) = child.next_line().await {
            if line.stream == StdioKind::Stderr {
                tail.push(line.text);
                if tail.len() > STDERR_TAIL {
                    tail.remove(0);
                }
            }
        }
        Err(RuntimeError::message(format!(
            "ssh refused the forward: {}",
            tail.join("; ")
        )))
    }
}

#[cfg(test)]
mod tests;
