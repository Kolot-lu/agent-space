//! Spawns OS processes with line-streamed stdio and process-tree kill.

use super::child::ChildHandle;
use crate::RuntimeError;
use kas_app::{OutputMode, StdinMode};
use std::ffi::OsStr;
use std::path::Path;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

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

/// Stdio choices for [`ProcessRunner::spawn_with`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpawnOptions {
    stdin: Option<StdinMode>,
    output: OutputMode,
}

impl SpawnOptions {
    /// Explicit stdin connection and output streams.
    #[must_use]
    pub fn new(stdin: StdinMode, output: OutputMode) -> Self {
        Self {
            stdin: Some(stdin),
            output,
        }
    }

    /// Stdin inherited from the daemon, stdout and stderr merged ([`ProcessRunner::spawn`]).
    #[must_use]
    pub fn inherited_stdin_merged() -> Self {
        Self {
            stdin: None,
            output: OutputMode::Merged,
        }
    }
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
    /// Stdout and stderr are merged into a line stream on the returned handle; stdin is
    /// inherited.
    ///
    /// # Errors
    /// Returns [`RuntimeError`] when the process cannot be started.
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
        self.spawn_with(
            program,
            args,
            cwd,
            env,
            SpawnOptions::inherited_stdin_merged(),
        )
        .await
    }

    /// Like [`Self::spawn`] with explicit stdin and output choices.
    ///
    /// # Errors
    /// Returns [`RuntimeError`] when the process cannot be started.
    // Async for a stable awaitable API; `Command::spawn` itself is currently sync.
    #[allow(clippy::unused_async, clippy::unused_async_trait_impl)]
    pub async fn spawn_with<P, A>(
        &self,
        program: P,
        args: &[A],
        cwd: &Path,
        env: &[(&str, &str)],
        options: SpawnOptions,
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
        match options.stdin {
            Some(StdinMode::Null) => {
                command.stdin(Stdio::null());
            }
            Some(StdinMode::Piped) => {
                command.stdin(Stdio::piped());
            }
            None => {}
        }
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
        let stdin = child.stdin.take();
        let (tx, rx) = mpsc::channel(256);
        match options.output {
            OutputMode::Merged => spawn_line_pump(stderr, StdioKind::Stderr, tx.clone()),
            OutputMode::Stdout => spawn_drain(stderr),
        }
        spawn_line_pump(stdout, StdioKind::Stdout, tx);

        Ok(ChildHandle::new(pid, child, stdin, rx))
    }
}

/// Reads `\n`-separated lines, strips a trailing `\r`, decodes lossily (bad bytes never end
/// the stream).
fn spawn_line_pump<R>(reader: R, kind: StdioKind, tx: mpsc::Sender<ProcessLine>)
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut reader = BufReader::new(reader);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            if buf.last() == Some(&b'\n') {
                buf.pop();
            }
            if buf.last() == Some(&b'\r') {
                buf.pop();
            }
            let text = String::from_utf8_lossy(&buf).into_owned();
            if tx.send(ProcessLine { stream: kind, text }).await.is_err() {
                break;
            }
        }
    });
}

fn spawn_drain<R>(mut reader: R)
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let _ = tokio::io::copy(&mut reader, &mut tokio::io::sink()).await;
    });
}

#[cfg(unix)]
fn configure_process_group(command: &mut Command) {
    // New process group with pgid == pid so `kill -TERM -<pid>` hits the tree.
    command.process_group(0);
}

#[cfg(windows)]
fn configure_process_group(_command: &mut Command) {}
