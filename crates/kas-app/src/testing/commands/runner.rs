//! Scripted [`CommandRunner`] and [`RunningProcess`] fakes.

use crate::ports::{CommandRunner, PipedProcess, RunningProcess};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;

/// Script describing one fake process returned by [`FakeCommandRunner`].
#[derive(Debug, Clone)]
pub struct FakeProcessScript {
    /// Output lines (stdout/stderr merged), delivered in order.
    pub lines: Vec<String>,
    /// Exit code when not killed.
    pub exit_code: i32,
    /// Optional delay before each line and before wait completes.
    pub delay: Option<Duration>,
    /// Optional resident-set size reported by [`RunningProcess::tree_rss_bytes`].
    pub rss_bytes: Option<u64>,
    /// Optional pid.
    pub pid: Option<u32>,
}

impl Default for FakeProcessScript {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            exit_code: 0,
            delay: None,
            rss_bytes: None,
            pid: Some(1),
        }
    }
}

impl FakeProcessScript {
    /// Long-lived process used to keep a run in [`kas_domain::CommandStatus::Running`].
    #[must_use]
    pub fn hanging(pid: u32) -> Self {
        Self {
            lines: Vec::new(),
            exit_code: 0,
            delay: Some(Duration::from_secs(60)),
            rss_bytes: Some(1024),
            pid: Some(pid),
        }
    }
}

struct FakeProcessInner {
    lines: VecDeque<String>,
    exit_code: i32,
    delay: Option<Duration>,
    rss_bytes: Option<u64>,
    pid: Option<u32>,
    killed: bool,
    stdin: Vec<u8>,
    stdin_closed: bool,
}

/// Scripted [`RunningProcess`] used by [`FakeCommandRunner`].
pub struct FakeProcess {
    inner: Mutex<FakeProcessInner>,
    notify: Notify,
}

impl FakeProcess {
    pub(crate) fn from_script(script: FakeProcessScript) -> Self {
        Self {
            inner: Mutex::new(FakeProcessInner {
                lines: script.lines.into(),
                exit_code: script.exit_code,
                delay: script.delay,
                rss_bytes: script.rss_bytes,
                pid: script.pid,
                killed: false,
                stdin: Vec::new(),
                stdin_closed: false,
            }),
            notify: Notify::new(),
        }
    }

    /// Whether [`RunningProcess::kill_tree`] was called.
    #[must_use]
    pub fn was_killed(&self) -> bool {
        lock(&self.inner).killed
    }

    /// Bytes written through [`PipedProcess::write_stdin`] so far.
    #[must_use]
    pub fn stdin_bytes(&self) -> Vec<u8> {
        lock(&self.inner).stdin.clone()
    }

    /// Whether [`PipedProcess::close_stdin`] was called.
    #[must_use]
    pub fn stdin_closed(&self) -> bool {
        lock(&self.inner).stdin_closed
    }

    /// Overrides the reported resident-set size.
    pub fn set_rss_bytes(&self, bytes: Option<u64>) {
        lock(&self.inner).rss_bytes = bytes;
    }
}

#[async_trait::async_trait]
impl RunningProcess for FakeProcess {
    fn pid(&self) -> Option<u32> {
        lock(&self.inner).pid
    }

    async fn next_line(&self) -> Option<String> {
        let delay = lock(&self.inner).delay;
        if let Some(delay) = delay {
            tokio::time::sleep(delay).await;
        }
        let mut inner = lock(&self.inner);
        if inner.killed {
            return None;
        }
        inner.lines.pop_front()
    }

    async fn wait(&self) -> AppResult<i32> {
        let delay = lock(&self.inner).delay;
        let killed = lock(&self.inner).killed;
        if let Some(delay) = delay
            && !killed
        {
            tokio::select! {
                () = tokio::time::sleep(delay) => {}
                () = self.notify.notified() => {}
            }
        }
        let inner = lock(&self.inner);
        if inner.killed {
            Ok(137)
        } else {
            Ok(inner.exit_code)
        }
    }

    async fn kill_tree(&self) -> AppResult<()> {
        let mut inner = lock(&self.inner);
        inner.killed = true;
        inner.lines.clear();
        drop(inner);
        self.notify.notify_waiters();
        Ok(())
    }

    fn tree_rss_bytes(&self) -> Option<u64> {
        lock(&self.inner).rss_bytes
    }
}

#[async_trait::async_trait]
impl PipedProcess for FakeProcess {
    async fn write_stdin(&self, bytes: &[u8]) -> AppResult<()> {
        let mut inner = lock(&self.inner);
        if inner.stdin_closed || inner.killed {
            return Err(AppError::Runtime("fake process stdin is closed".to_owned()));
        }
        inner.stdin.extend_from_slice(bytes);
        Ok(())
    }

    async fn close_stdin(&self) -> AppResult<()> {
        lock(&self.inner).stdin_closed = true;
        Ok(())
    }
}

/// Scripted [`CommandRunner`] that yields [`FakeProcess`] instances in order.
#[derive(Default)]
pub struct FakeCommandRunner {
    scripts: Mutex<VecDeque<FakeProcessScript>>,
    spawned: Mutex<Vec<Arc<FakeProcess>>>,
    /// When set, each spawn waits for a notification before continuing.
    spawn_gate: Mutex<Option<Arc<Notify>>>,
    /// How many times [`CommandRunner::spawn`] was entered (including gated waits).
    spawn_entries: AtomicUsize,
    /// Extra env passed to each [`CommandRunner::spawn`], oldest first.
    spawn_envs: Mutex<Vec<Vec<(String, String)>>>,
}

impl FakeCommandRunner {
    /// Creates an empty runner (spawn fails until a script is queued).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues a process script for the next [`CommandRunner::spawn`].
    pub fn push_script(&self, script: FakeProcessScript) {
        lock(&self.scripts).push_back(script);
    }

    /// Processes spawned so far, in order.
    #[must_use]
    pub fn spawned(&self) -> Vec<Arc<FakeProcess>> {
        lock(&self.spawned).clone()
    }

    /// Holds every spawn until `gate` is notified (for admission race tests).
    pub fn set_spawn_gate(&self, gate: Arc<Notify>) {
        *lock(&self.spawn_gate) = Some(gate);
    }

    /// Clears a previously set spawn gate.
    pub fn clear_spawn_gate(&self) {
        *lock(&self.spawn_gate) = None;
    }

    /// Number of times spawn was entered (increments before waiting on a gate).
    #[must_use]
    pub fn spawn_entries(&self) -> usize {
        self.spawn_entries.load(Ordering::SeqCst)
    }

    /// Extra environment of each spawn, oldest first.
    #[must_use]
    pub fn spawn_envs(&self) -> Vec<Vec<(String, String)>> {
        lock(&self.spawn_envs).clone()
    }
}

#[async_trait::async_trait]
impl CommandRunner for FakeCommandRunner {
    async fn spawn(
        &self,
        _argv: &[String],
        _cwd: &Path,
        extra_env: &[(String, String)],
    ) -> AppResult<Box<dyn RunningProcess>> {
        lock(&self.spawn_envs).push(extra_env.to_vec());
        self.spawn_entries.fetch_add(1, Ordering::SeqCst);
        let gate = lock(&self.spawn_gate).clone();
        if let Some(gate) = gate {
            gate.notified().await;
        }
        let process = next_scripted(&self.scripts, &self.spawned, "fake command runner")?;
        Ok(Box::new(process))
    }
}

/// Pops the next queued script into a [`FakeProcess`] and records it as spawned.
pub(super) fn next_scripted(
    scripts: &Mutex<VecDeque<FakeProcessScript>>,
    spawned: &Mutex<Vec<Arc<FakeProcess>>>,
    who: &str,
) -> AppResult<Arc<FakeProcess>> {
    let script = lock(scripts)
        .pop_front()
        .ok_or_else(|| AppError::Runtime(format!("{who} has no script queued")))?;
    let process = Arc::new(FakeProcess::from_script(script));
    lock(spawned).push(Arc::clone(&process));
    Ok(process)
}
