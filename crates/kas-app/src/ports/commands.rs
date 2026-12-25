//! Ports for system load sampling, process spawning and progress parsing.

use crate::AppResult;
use kas_domain::CommandProgress;
use std::path::Path;
use std::sync::Arc;
use time::OffsetDateTime;

/// What the daemon does when RAM stays above the act threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MemoryPolicy {
    /// Only warn; never kill.
    Warn,
    /// Daemon stays hands-off; the UI asks the user.
    #[default]
    Ask,
    /// Kill the newest running heavy command (with cool-down).
    Auto,
}

impl MemoryPolicy {
    /// Wire / storage label (`warn` | `ask` | `auto`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Warn => "warn",
            Self::Ask => "ask",
            Self::Auto => "auto",
        }
    }

    /// Parses a wire / storage label.
    #[must_use]
    pub fn parse(label: &str) -> Option<Self> {
        match label {
            "warn" => Some(Self::Warn),
            "ask" => Some(Self::Ask),
            "auto" => Some(Self::Auto),
            _ => None,
        }
    }
}

/// Per-device admission and memory-guard settings (Settings › Resources later).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandLimits {
    /// Max concurrent heavy commands (default 2).
    pub heavy_cap: u32,
    /// Start heavy only if available RAM percent is at least this (default 15).
    pub min_ram_available_percent: u8,
    /// Start heavy only if CPU percent is at most this (default 90).
    pub max_cpu_percent: u8,
    /// Act when used RAM percent reaches this (default 95; must exceed the warn threshold, ≤ 99).
    pub act_ram_percent: u8,
    /// Behaviour at the act threshold (default [`MemoryPolicy::Ask`]).
    pub memory_policy: MemoryPolicy,
}

impl Default for CommandLimits {
    fn default() -> Self {
        Self {
            heavy_cap: 2,
            min_ram_available_percent: 15,
            max_cpu_percent: 90,
            act_ram_percent: 95,
            memory_policy: MemoryPolicy::Ask,
        }
    }
}

impl CommandLimits {
    /// Warn threshold as used-RAM percent (`100 − min_ram_available_percent`).
    #[must_use]
    pub fn warn_ram_percent(&self) -> u8 {
        100u8.saturating_sub(self.min_ram_available_percent)
    }

    /// Checks act threshold against the warn threshold and the ≤ 99 cap.
    ///
    /// # Errors
    /// [`crate::AppError::Validation`] when the act threshold is not strictly above the warn
    /// threshold or is greater than 99.
    pub fn validate(&self) -> AppResult<()> {
        let warn = self.warn_ram_percent();
        if self.act_ram_percent <= warn {
            return Err(crate::AppError::Validation(format!(
                "act_ram_percent ({}) must be greater than the warn threshold ({warn})",
                self.act_ram_percent
            )));
        }
        if self.act_ram_percent > 99 {
            return Err(crate::AppError::Validation(
                "act_ram_percent must be at most 99".to_owned(),
            ));
        }
        Ok(())
    }
}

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

impl SystemLoad {
    /// Available RAM as a percentage of total.
    ///
    /// Uses [`Self::ram_available_bytes`] (reclaimable caches count as free). When the
    /// total is unknown, falls back to `100 - ram_used_percent`.
    #[must_use]
    pub fn available_ram_percent(&self) -> u8 {
        if self.ram_total_bytes == 0 {
            return 100u8.saturating_sub(self.ram_used_percent);
        }
        let percent = u128::from(self.ram_available_bytes) * 100 / u128::from(self.ram_total_bytes);
        u8::try_from(percent.min(100)).unwrap_or(100)
    }
}

/// Samples RAM/swap/CPU. Implemented in `kas-runtime` with `sysinfo`.
pub trait SystemMonitor: Send + Sync {
    /// Returns a fresh load sample.
    fn sample(&self) -> SystemLoad;

    /// CPU used by this process as a percent of the whole machine, as of the last sample.
    ///
    /// Lets the governor tell the load of other programs from its own work.
    fn own_cpu_percent(&self) -> u8 {
        0
    }
}

/// A started process: line stream, exit, tree kill, resident memory.
#[async_trait::async_trait]
pub trait RunningProcess: Send + Sync {
    /// OS process id when known.
    fn pid(&self) -> Option<u32>;

    /// Next output line from the streams chosen at spawn (`CommandRunner`: stdout and stderr
    /// merged); `None` after the streams close.
    async fn next_line(&self) -> Option<String>;

    /// Waits for exit and returns the code (signal deaths map to 128 + signal on Unix).
    async fn wait(&self) -> AppResult<i32>;

    /// Kills the whole process tree. Idempotent.
    async fn kill_tree(&self) -> AppResult<()>;

    /// Current resident memory of the tree in bytes, when the platform can tell.
    fn tree_rss_bytes(&self) -> Option<u64>;
}

#[async_trait::async_trait]
impl<P> RunningProcess for Arc<P>
where
    P: RunningProcess + ?Sized,
{
    fn pid(&self) -> Option<u32> {
        (**self).pid()
    }

    async fn next_line(&self) -> Option<String> {
        (**self).next_line().await
    }

    async fn wait(&self) -> AppResult<i32> {
        (**self).wait().await
    }

    async fn kill_tree(&self) -> AppResult<()> {
        (**self).kill_tree().await
    }

    fn tree_rss_bytes(&self) -> Option<u64> {
        (**self).tree_rss_bytes()
    }
}

/// Starts processes for commands. Implemented in `kas-runtime` over `ProcessRunner`.
#[async_trait::async_trait]
pub trait CommandRunner: Send + Sync {
    /// Spawns `argv` in `cwd` with extra environment bindings.
    async fn spawn(
        &self,
        argv: &[String],
        cwd: &Path,
        extra_env: &[(String, String)],
    ) -> AppResult<Box<dyn RunningProcess>>;
}

/// Incremental progress parser for one run.
pub trait ProgressParser: Send {
    /// Feeds one output line; returns new progress when the line changed it.
    fn feed(&mut self, line: &str) -> Option<CommandProgress>;

    /// Failing test / case names collected while feeding (default: none).
    fn failures(&self) -> Vec<String> {
        Vec::new()
    }
}

/// Picks a parser by argv. Implemented in `kas-runtime`; `None` → no progress.
pub trait ProgressParsers: Send + Sync {
    /// Returns a parser suited to `argv`, or `None` when none matches.
    fn for_argv(&self, argv: &[String]) -> Option<Box<dyn ProgressParser>>;
}
