//! Fakes for command ports: system monitor, runner, progress parsers.

use crate::ports::{
    CommandRunner, ProgressParser, ProgressParsers, RunningProcess, SystemLoad, SystemMonitor,
};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::CommandProgress;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use time::OffsetDateTime;
use tokio::sync::Notify;

/// Controllable [`SystemMonitor`] with a settable load sample.
#[derive(Debug)]
pub struct FakeSystemMonitor {
    load: Mutex<SystemLoad>,
}

impl FakeSystemMonitor {
    /// Creates a monitor with a zeroed load at UNIX epoch.
    #[must_use]
    pub fn new() -> Self {
        Self {
            load: Mutex::new(SystemLoad {
                ram_used_percent: 0,
                ram_total_bytes: 0,
                ram_available_bytes: 0,
                swap_used_percent: 0,
                cpu_percent: 0,
                sampled_at: OffsetDateTime::UNIX_EPOCH,
            }),
        }
    }

    /// Replaces the sample returned by [`SystemMonitor::sample`].
    pub fn set_load(&self, load: SystemLoad) {
        *lock(&self.load) = load;
    }

    /// Load sample that admits heavy work under default [`crate::CommandLimits`].
    #[must_use]
    pub fn admitting_load() -> SystemLoad {
        SystemLoad {
            ram_used_percent: 40,
            ram_total_bytes: 16 << 30,
            ram_available_bytes: 10 << 30,
            swap_used_percent: 0,
            cpu_percent: 20,
            sampled_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    /// Load sample with the given used-RAM percent (16 GiB total, CPU 20 %).
    #[must_use]
    pub fn load_with_ram(ram_used_percent: u8) -> SystemLoad {
        let mut load = Self::admitting_load();
        load.ram_used_percent = ram_used_percent;
        load.ram_available_bytes =
            u64::from(100u8.saturating_sub(ram_used_percent)) * (load.ram_total_bytes / 100);
        load
    }

    /// Sets [`Self::admitting_load`] as the current sample.
    pub fn set_admitting_load(&self) {
        self.set_load(Self::admitting_load());
    }
}

impl Default for FakeSystemMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemMonitor for FakeSystemMonitor {
    fn sample(&self) -> SystemLoad {
        lock(&self.load).clone()
    }
}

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
}

/// Scripted [`RunningProcess`] used by [`FakeCommandRunner`].
pub struct FakeProcess {
    inner: Mutex<FakeProcessInner>,
    notify: Notify,
}

impl FakeProcess {
    fn from_script(script: FakeProcessScript) -> Self {
        Self {
            inner: Mutex::new(FakeProcessInner {
                lines: script.lines.into(),
                exit_code: script.exit_code,
                delay: script.delay,
                rss_bytes: script.rss_bytes,
                pid: script.pid,
                killed: false,
            }),
            notify: Notify::new(),
        }
    }

    /// Whether [`RunningProcess::kill_tree`] was called.
    #[must_use]
    pub fn was_killed(&self) -> bool {
        lock(&self.inner).killed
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
        if let Some(delay) = delay {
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

/// Scripted [`CommandRunner`] that yields [`FakeProcess`] instances in order.
#[derive(Default)]
pub struct FakeCommandRunner {
    scripts: Mutex<VecDeque<FakeProcessScript>>,
    spawned: Mutex<Vec<Arc<FakeProcess>>>,
    /// When set, each spawn waits for a notification before continuing.
    spawn_gate: Mutex<Option<Arc<Notify>>>,
    /// How many times [`CommandRunner::spawn`] was entered (including gated waits).
    spawn_entries: AtomicUsize,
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
}

#[async_trait::async_trait]
impl CommandRunner for FakeCommandRunner {
    async fn spawn(
        &self,
        _argv: &[String],
        _cwd: &Path,
        _extra_env: &[(String, String)],
    ) -> AppResult<Box<dyn RunningProcess>> {
        self.spawn_entries.fetch_add(1, Ordering::SeqCst);
        let gate = lock(&self.spawn_gate).clone();
        if let Some(gate) = gate {
            gate.notified().await;
        }
        let script = lock(&self.scripts).pop_front().ok_or_else(|| {
            AppError::Runtime("fake command runner has no script queued".to_owned())
        })?;
        let process = Arc::new(FakeProcess::from_script(script));
        lock(&self.spawned).push(Arc::clone(&process));
        Ok(Box::new(FakeProcessHandle { process }))
    }
}

/// Thin handle so `Box<dyn RunningProcess>` can share state with [`FakeCommandRunner::spawned`].
struct FakeProcessHandle {
    process: Arc<FakeProcess>,
}

#[async_trait::async_trait]
impl RunningProcess for FakeProcessHandle {
    fn pid(&self) -> Option<u32> {
        self.process.pid()
    }

    async fn next_line(&self) -> Option<String> {
        self.process.next_line().await
    }

    async fn wait(&self) -> AppResult<i32> {
        self.process.wait().await
    }

    async fn kill_tree(&self) -> AppResult<()> {
        self.process.kill_tree().await
    }

    fn tree_rss_bytes(&self) -> Option<u64> {
        self.process.tree_rss_bytes()
    }
}

/// Parser that maps lines `progress P F S T` to [`CommandProgress::Tests`].
#[derive(Debug, Default)]
pub struct FakeProgressParser;

impl ProgressParser for FakeProgressParser {
    fn feed(&mut self, line: &str) -> Option<CommandProgress> {
        let mut parts = line.split_whitespace();
        if parts.next() != Some("progress") {
            return None;
        }
        let passed = parts.next()?.parse().ok()?;
        let failed = parts.next()?.parse().ok()?;
        let skipped = parts.next()?.parse().ok()?;
        let total = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(CommandProgress::Tests {
            passed,
            failed,
            skipped,
            total: Some(total),
        })
    }
}

/// [`ProgressParsers`] that always returns a [`FakeProgressParser`].
#[derive(Debug, Default, Clone, Copy)]
pub struct FakeProgressParsers;

impl FakeProgressParsers {
    /// Creates the fake registry.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl ProgressParsers for FakeProgressParsers {
    fn for_argv(&self, _argv: &[String]) -> Option<Box<dyn ProgressParser>> {
        Some(Box::new(FakeProgressParser))
    }
}
