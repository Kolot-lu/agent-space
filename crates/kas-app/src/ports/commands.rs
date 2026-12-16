//! Ports for system load sampling, process spawning and progress parsing.

use crate::AppResult;
use kas_domain::CommandProgress;
use std::path::Path;
use time::OffsetDateTime;

/// Machine load sample. Percentages are 0–100.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemLoad {
    /// Used RAM percent.
    pub ram_used_percent: u8,
    /// Total physical RAM in bytes.
    pub ram_total_bytes: u64,
    /// Available RAM in bytes.
    pub ram_available_bytes: u64,
    /// Used swap percent.
    pub swap_used_percent: u8,
    /// CPU utilization percent.
    pub cpu_percent: u8,
    /// When the sample was taken.
    pub sampled_at: OffsetDateTime,
}

/// Samples RAM/swap/CPU. Implemented in `kas-runtime` with `sysinfo`.
pub trait SystemMonitor: Send + Sync {
    /// Returns a fresh load sample.
    fn sample(&self) -> SystemLoad;
}

/// A started process: line stream, exit, tree kill, resident memory.
#[async_trait::async_trait]
pub trait RunningProcess: Send + Sync {
    /// OS process id when known.
    fn pid(&self) -> Option<u32>;

    /// Next output line (stdout and stderr merged); `None` after both streams close.
    async fn next_line(&self) -> Option<String>;

    /// Waits for exit and returns the code (signal deaths map to 128 + signal on Unix).
    async fn wait(&self) -> AppResult<i32>;

    /// Kills the whole process tree. Idempotent.
    async fn kill_tree(&self) -> AppResult<()>;

    /// Current resident memory of the tree in bytes, when the platform can tell.
    fn tree_rss_bytes(&self) -> Option<u64>;
}

/// Starts processes for commands. Implemented in `kas-runtime` over `ProcessRunner`.
#[async_trait::async_trait]
pub trait CommandRunner: Send + Sync {
    /// Spawns `argv` in `cwd` with extra environment bindings.
    async fn spawn(
        &self,
        argv: &[String],
        cwd: &Path,
        env: &[(String, String)],
    ) -> AppResult<Box<dyn RunningProcess>>;
}

/// Incremental progress parser for one run.
pub trait ProgressParser: Send {
    /// Feeds one output line; returns new progress when the line changed it.
    fn feed(&mut self, line: &str) -> Option<CommandProgress>;
}

/// Picks a parser by argv. Implemented in `kas-runtime`; `None` → no progress.
pub trait ProgressParsers: Send + Sync {
    /// Returns a parser suited to `argv`, or `None` when none matches.
    fn for_argv(&self, argv: &[String]) -> Option<Box<dyn ProgressParser>>;
}
