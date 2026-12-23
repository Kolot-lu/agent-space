//! Handle to a spawned child: line stream, stdin pipe, exit status and tree kill.

use super::kill;
use super::runner::ProcessLine;
use crate::RuntimeError;
use std::process::ExitStatus;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, ChildStdin};
use tokio::sync::{Mutex, mpsc};

/// Longest wait for the killed root to be reaped at the end of [`ChildHandle::kill_tree`].
const REAP_WAIT: Duration = Duration::from_secs(1);

/// Handle to a running (or recently exited) child.
///
/// Dropping a handle whose child was neither reaped nor tree-killed starts a best-effort
/// tree kill on the current tokio runtime.
pub struct ChildHandle {
    pid: u32,
    inner: Mutex<ChildState>,
    lines: Mutex<mpsc::Receiver<ProcessLine>>,
    stdin: Mutex<Option<ChildStdin>>,
    tree_killed: AtomicBool,
}

struct ChildState {
    child: Option<Child>,
    exit: Option<ExitStatus>,
}

impl ChildHandle {
    pub(super) fn new(
        pid: u32,
        child: Child,
        stdin: Option<ChildStdin>,
        lines: mpsc::Receiver<ProcessLine>,
    ) -> Self {
        Self {
            pid,
            inner: Mutex::new(ChildState {
                child: Some(child),
                exit: None,
            }),
            lines: Mutex::new(lines),
            stdin: Mutex::new(stdin),
            tree_killed: AtomicBool::new(false),
        }
    }

    /// OS process id of the root child.
    #[must_use]
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Kills the process tree (see [`kill::kill_tree`] / [`crate::KILL_TREE_GRACE`]).
    ///
    /// Reaps the root while waiting, then signals the root [`Child`] too so a failed group kill
    /// still stops the process we spawned, and reaps it (bounded wait). Idempotent: after one completed tree kill further
    /// calls return at once.
    ///
    /// # Errors
    /// Returns [`RuntimeError`] when the platform kill helper fails.
    pub async fn kill_tree(&self) -> Result<(), RuntimeError> {
        if self.tree_killed.load(Ordering::Acquire) {
            return Ok(());
        }
        // Windows reuses pids quickly; never signal a pid after its root was reaped.
        if cfg!(windows) && self.is_reaped() {
            self.tree_killed.store(true, Ordering::Release);
            return Ok(());
        }
        kill::kill_tree_reaping(self.pid, || self.try_reap()).await?;
        let mut inner = self.inner.lock().await;
        if let Some(child) = inner.child.as_mut() {
            let _ = child.start_kill();
            // Reap the root so it does not linger as a zombie (zombies do not keep a group alive).
            if let Ok(Ok(status)) = tokio::time::timeout(REAP_WAIT, child.wait()).await {
                inner.exit = Some(status);
                inner.child = None;
            }
        }
        drop(inner);
        self.tree_killed.store(true, Ordering::Release);
        Ok(())
    }

    /// Waits for the root child to exit and returns its exit code.
    ///
    /// `None` means the process was terminated by a signal (Unix) or the code
    /// was otherwise unavailable.
    ///
    /// # Errors
    /// Returns [`RuntimeError`] when waiting on the OS process fails.
    pub async fn wait(&self) -> Result<Option<i32>, RuntimeError> {
        Ok(self.wait_status().await?.code())
    }

    /// Waits like [`Self::wait`], mapping Unix signal deaths to `128 + signal`.
    ///
    /// # Errors
    /// Returns [`RuntimeError`] when waiting on the OS process fails.
    pub async fn wait_code(&self) -> Result<i32, RuntimeError> {
        Ok(exit_code(self.wait_status().await?))
    }

    async fn wait_status(&self) -> Result<ExitStatus, RuntimeError> {
        let mut inner = self.inner.lock().await;
        if let Some(status) = inner.exit {
            return Ok(status);
        }
        let child = inner
            .child
            .as_mut()
            .ok_or_else(|| RuntimeError::message("child handle already consumed"))?;
        let status = child
            .wait()
            .await
            .map_err(|source| RuntimeError::io("wait for child", source))?;
        inner.exit = Some(status);
        inner.child = None;
        Ok(status)
    }

    /// Next stdout/stderr line; `None` when the streams have closed.
    pub async fn next_line(&self) -> Option<ProcessLine> {
        self.lines.lock().await.recv().await
    }

    /// Writes all of `bytes` to the child's stdin and flushes.
    ///
    /// # Errors
    /// Returns [`RuntimeError`] when stdin is not piped, already closed, or the pipe broke.
    pub async fn write_stdin(&self, bytes: &[u8]) -> Result<(), RuntimeError> {
        let mut guard = self.stdin.lock().await;
        let stdin = guard
            .as_mut()
            .ok_or_else(|| RuntimeError::message("child stdin is not piped or already closed"))?;
        stdin
            .write_all(bytes)
            .await
            .map_err(|source| RuntimeError::io("write child stdin", source))?;
        stdin
            .flush()
            .await
            .map_err(|source| RuntimeError::io("flush child stdin", source))
    }

    /// Closes the child's stdin (EOF). Idempotent.
    pub async fn close_stdin(&self) {
        if let Some(mut stdin) = self.stdin.lock().await.take() {
            let _ = stdin.shutdown().await;
        }
    }

    /// Whether the root has been reaped (exit status known).
    fn is_reaped(&self) -> bool {
        self.inner
            .try_lock()
            .is_ok_and(|inner| inner.exit.is_some())
    }

    /// Reaps an exited root without blocking. A task inside [`Self::wait`] holds the lock and
    /// reaps instead.
    fn try_reap(&self) {
        let Ok(mut inner) = self.inner.try_lock() else {
            return;
        };
        let Some(child) = inner.child.as_mut() else {
            return;
        };
        if let Ok(Some(status)) = child.try_wait() {
            inner.exit = Some(status);
            inner.child = None;
        }
    }
}

impl Drop for ChildHandle {
    fn drop(&mut self) {
        if *self.tree_killed.get_mut() {
            return;
        }
        let inner = self.inner.get_mut();
        if inner.exit.is_some() {
            return;
        }
        if cfg!(windows)
            && let Some(child) = inner.child.as_mut()
            && matches!(child.try_wait(), Ok(Some(_)))
        {
            return;
        }
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            let pid = self.pid;
            runtime.spawn(async move {
                let _ = kill::kill_tree(pid).await;
            });
        }
    }
}

#[cfg(unix)]
fn exit_code(status: ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal))
        .unwrap_or(1)
}

#[cfg(windows)]
fn exit_code(status: ExitStatus) -> i32 {
    status.code().unwrap_or(1)
}
