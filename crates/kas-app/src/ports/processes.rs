//! Port for processes with an optional stdin pipe and a whole-tree kill (agent CLIs, probes).

use crate::ports::RunningProcess;
use crate::{AppError, AppResult};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// What the child's standard input is connected to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StdinMode {
    /// The null device. [`PipedProcess::write_stdin`] fails.
    #[default]
    Null,
    /// A pipe written through [`PipedProcess::write_stdin`].
    Piped,
}

/// Which streams [`RunningProcess::next_line`] yields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputMode {
    /// Stdout only. Stderr is still drained (so the child never blocks on it) and dropped.
    #[default]
    Stdout,
    /// Stdout and stderr interleaved in arrival order.
    Merged,
}

/// One process to start. `env` is added on top of the daemon's environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSpec {
    /// Program path or bare name.
    pub program: PathBuf,
    /// Arguments after the program.
    pub args: Vec<String>,
    /// Working directory.
    pub cwd: PathBuf,
    /// Extra environment bindings.
    pub env: Vec<(String, String)>,
    /// Stdin connection.
    pub stdin: StdinMode,
    /// Streams yielded by the line stream.
    pub output: OutputMode,
}

impl ProcessSpec {
    /// `program` in `cwd`, no args, no extra env, null stdin, stdout only.
    #[must_use]
    pub fn new(program: impl Into<PathBuf>, cwd: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            cwd: cwd.into(),
            env: Vec::new(),
            stdin: StdinMode::Null,
            output: OutputMode::Stdout,
        }
    }

    /// Appends arguments.
    #[must_use]
    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }

    /// Appends environment bindings (later bindings win).
    #[must_use]
    pub fn env<I, K, V>(mut self, env: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        self.env.extend(
            env.into_iter()
                .map(|(key, value)| (key.into(), value.into())),
        );
        self
    }

    /// Connects stdin to a pipe.
    #[must_use]
    pub fn piped_stdin(mut self) -> Self {
        self.stdin = StdinMode::Piped;
        self
    }

    /// Yields stdout and stderr lines.
    #[must_use]
    pub fn merged_output(mut self) -> Self {
        self.output = OutputMode::Merged;
        self
    }
}

/// Most bytes [`ProcessSpawner::output`] keeps.
pub const PROCESS_OUTPUT_CAP: usize = 64 * 1024;

/// Result of [`ProcessSpawner::output`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessOutput {
    /// Exit code; signal deaths map to 128 + signal on Unix (as [`RunningProcess::wait`]).
    pub exit_code: i32,
    /// Lines joined with `\n`, capped at [`PROCESS_OUTPUT_CAP`] bytes (the rest is dropped).
    pub text: String,
}

impl ProcessOutput {
    /// Whether the process exited with code 0.
    #[must_use]
    pub fn success(&self) -> bool {
        self.exit_code == 0
    }
}

/// A started process with an optional stdin pipe.
///
/// Everything of [`RunningProcess`] applies: `next_line` yields the streams chosen by
/// [`OutputMode`]; `kill_tree` kills the whole process tree.
#[async_trait::async_trait]
pub trait PipedProcess: RunningProcess {
    /// Writes all of `bytes` to stdin and flushes.
    ///
    /// # Errors
    /// [`AppError::Runtime`] when stdin is [`StdinMode::Null`], already closed, or the pipe broke.
    async fn write_stdin(&self, bytes: &[u8]) -> AppResult<()>;

    /// Closes stdin (the child reads EOF). Idempotent; a no-op for [`StdinMode::Null`].
    ///
    /// # Errors
    /// [`AppError::Runtime`] when flushing the pipe fails.
    async fn close_stdin(&self) -> AppResult<()>;
}

/// Starts processes whose whole tree the runtime can kill. Implemented in `kas-runtime`.
#[async_trait::async_trait]
pub trait ProcessSpawner: Send + Sync {
    /// Spawns `spec`.
    ///
    /// # Errors
    /// [`AppError::Runtime`] when the program cannot be started.
    async fn spawn(&self, spec: ProcessSpec) -> AppResult<Arc<dyn PipedProcess>>;

    /// Runs `spec` to the end and collects its output (short probes). Not meant to be overridden.
    ///
    /// Closes stdin, reads lines until the stream ends, then waits. When `limit` passes first,
    /// kills the tree, reaps the child and fails.
    ///
    /// # Errors
    /// Spawn errors, wait errors, or [`AppError::Runtime`] on timeout.
    async fn output(&self, spec: ProcessSpec, limit: Duration) -> AppResult<ProcessOutput> {
        let label = program_label(&spec);
        let process = self.spawn(spec).await?;
        collect_output(process.as_ref(), limit, &label).await
    }
}

fn program_label(spec: &ProcessSpec) -> String {
    spec.program.file_name().map_or_else(
        || spec.program.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

async fn collect_output(
    process: &dyn PipedProcess,
    limit: Duration,
    label: &str,
) -> AppResult<ProcessOutput> {
    let _ = process.close_stdin().await;
    let run = async {
        let mut text = String::new();
        while let Some(line) = process.next_line().await {
            push_capped(&mut text, &line);
        }
        process
            .wait()
            .await
            .map(|exit_code| ProcessOutput { exit_code, text })
    };
    if let Ok(result) = tokio::time::timeout(limit, run).await {
        return result;
    }
    let _ = process.kill_tree().await;
    let _ = process.wait().await;
    Err(AppError::Runtime(format!(
        "`{label}` timed out after {} ms",
        limit.as_millis()
    )))
}

fn push_capped(text: &mut String, line: &str) {
    if text.len() >= PROCESS_OUTPUT_CAP {
        return;
    }
    if !text.is_empty() {
        text.push('\n');
    }
    let room = PROCESS_OUTPUT_CAP.saturating_sub(text.len());
    if line.len() <= room {
        text.push_str(line);
        return;
    }
    let mut end = room;
    while end > 0 && !line.is_char_boundary(end) {
        end -= 1;
    }
    text.push_str(&line[..end]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_capped_stops_at_cap_on_char_boundary() {
        let mut text = String::new();
        let line = "é".repeat(PROCESS_OUTPUT_CAP);
        push_capped(&mut text, &line);
        assert!(text.len() <= PROCESS_OUTPUT_CAP);
        assert!(text.len() > PROCESS_OUTPUT_CAP - 2);
        push_capped(&mut text, "more");
        assert!(!text.ends_with("more"));
    }

    #[test]
    fn spec_builder_sets_modes() {
        let spec = ProcessSpec::new("tool", "/")
            .args(["a", "b"])
            .env([("K", "V")])
            .piped_stdin()
            .merged_output();
        assert_eq!(spec.args, vec!["a".to_owned(), "b".to_owned()]);
        assert_eq!(spec.env, vec![("K".to_owned(), "V".to_owned())]);
        assert_eq!(spec.stdin, StdinMode::Piped);
        assert_eq!(spec.output, OutputMode::Merged);
        assert_eq!(program_label(&spec), "tool");
    }
}
