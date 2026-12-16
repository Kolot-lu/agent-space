//! Spawns OS processes with line-streamed stdio and process-tree kill.

use super::kill;
use crate::RuntimeError;
use std::ffi::OsStr;
use std::path::Path;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{Mutex, mpsc};

/// Which stdio stream a [`ProcessLine`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StdioKind {
    /// Child standard output.
    Stdout,
    /// Child standard error.
    Stderr,
}

/// One newline-terminated chunk from the child (newline stripped).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessLine {
    /// Stream the line was read from.
    pub stream: StdioKind,
    /// Line text without the trailing newline.
    pub text: String,
}

/// Spawns supervised child processes.
///
/// On Unix every child is placed in its own process group (`process_group(0)`).
/// On Windows, tree kill uses `taskkill /T` (no Job Object FFI under
/// workspace `unsafe_code = forbid`).
#[derive(Debug, Default, Clone)]
pub struct ProcessRunner;

impl ProcessRunner {
    /// Creates a runner. Stateless; cheap to clone or share.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Spawns `program` with `args` in `cwd`, applying optional `env` overrides.
    ///
    /// Stdout and stderr are merged into a line stream on the returned handle.
    ///
    /// # Errors
    /// Returns [`RuntimeError`] when the process cannot be started.
    // Async for a stable awaitable API; `Command::spawn` itself is currently sync.
    #[allow(clippy::unused_async, clippy::unused_async_trait_impl)]
    pub async fn spawn<P, A>(
        &self,
        program: P,
        args: &[A],
        cwd: &Path,
        env: &[(&str, &str)],
    ) -> Result<ChildHandle, RuntimeError>
    where
        P: AsRef<OsStr>,
        A: AsRef<OsStr>,
    {
        let mut command = Command::new(program);
        command
            .args(args)
            .current_dir(cwd)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        for (key, value) in env {
            command.env(key, value);
        }
        configure_process_group(&mut command);

        let mut child = command
            .spawn()
            .map_err(|source| RuntimeError::io("spawn process", source))?;
        let pid = child
            .id()
            .ok_or_else(|| RuntimeError::message("child exited before pid was available"))?;

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| RuntimeError::message("child stdout pipe missing"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| RuntimeError::message("child stderr pipe missing"))?;
        let (tx, rx) = mpsc::channel(256);
        spawn_line_pump(stdout, StdioKind::Stdout, tx.clone());
        spawn_line_pump(stderr, StdioKind::Stderr, tx);

        Ok(ChildHandle {
            pid,
            inner: Mutex::new(ChildState {
                child: Some(child),
                exit: ExitState::Pending,
            }),
            lines: Mutex::new(rx),
        })
    }
}

/// Handle to a running (or recently exited) child.
pub struct ChildHandle {
    pid: u32,
    inner: Mutex<ChildState>,
    lines: Mutex<mpsc::Receiver<ProcessLine>>,
}

struct ChildState {
    child: Option<Child>,
    exit: ExitState,
}

enum ExitState {
    Pending,
    Done(Option<i32>),
}

impl ChildHandle {
    /// OS process id of the root child.
    #[must_use]
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Kills the process tree (see [`kill::kill_tree`] / [`crate::KILL_TREE_GRACE`]).
    ///
    /// Also signals the root [`Child`] so a failed group kill still reaps the
    /// process we spawned.
    ///
    /// # Errors
    /// Returns [`RuntimeError`] when the platform kill helper fails.
    pub async fn kill_tree(&self) -> Result<(), RuntimeError> {
        kill::kill_tree(self.pid).await?;
        let mut inner = self.inner.lock().await;
        if let Some(child) = inner.child.as_mut() {
            let _ = child.start_kill();
        }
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
        let mut inner = self.inner.lock().await;
        if let ExitState::Done(code) = inner.exit {
            return Ok(code);
        }
        let mut child = inner
            .child
            .take()
            .ok_or_else(|| RuntimeError::message("child handle already consumed"))?;
        let status = child
            .wait()
            .await
            .map_err(|source| RuntimeError::io("wait for child", source))?;
        let code = status.code();
        inner.exit = ExitState::Done(code);
        Ok(code)
    }

    /// Next stdout/stderr line; `None` when both streams have closed.
    pub async fn next_line(&self) -> Option<ProcessLine> {
        self.lines.lock().await.recv().await
    }
}

fn spawn_line_pump<R>(reader: R, kind: StdioKind, tx: mpsc::Sender<ProcessLine>)
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut lines = BufReader::new(reader).lines();
        while let Ok(Some(text)) = lines.next_line().await {
            if tx.send(ProcessLine { stream: kind, text }).await.is_err() {
                break;
            }
        }
    });
}

#[cfg(unix)]
fn configure_process_group(command: &mut Command) {
    // New process group with pgid == pid so `kill -TERM -<pid>` hits the tree.
    command.process_group(0);
}

#[cfg(windows)]
fn configure_process_group(_command: &mut Command) {}
