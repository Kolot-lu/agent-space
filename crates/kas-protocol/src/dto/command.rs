//! Command-run and system-load DTOs on the wire.

use crate::ids::{AgentId, CommandId, ProjectId, TaskId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How KAS learned about the command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CommandOrigin {
    /// Started through MCP `run_command`.
    RunCommand,
    /// Started as an ACP client terminal.
    AcpTerminal,
    /// Observed in an agent's process tree without owning stdout.
    Observed,
}

/// Coarse command class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CommandClass {
    /// Unit/integration test runner.
    Test,
    /// End-to-end suite.
    E2e,
    /// Compile / typecheck / lint build.
    Build,
    /// Long-lived dev server.
    Server,
    /// Anything else.
    Other,
}

/// Who stopped a command.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Killer {
    /// The user from the UI.
    User,
    /// The project coordinator agent.
    Coordinator(AgentId),
    /// The owning worker agent.
    Agent(AgentId),
    /// Automatic resource guard.
    Guard,
}

/// Why a queued command waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum QueueReason {
    /// Heavy-command concurrency cap reached.
    HeavyCap {
        /// Currently running heavy commands.
        running: u32,
        /// Configured heavy cap.
        cap: u32,
    },
    /// Available RAM below the admission margin.
    Memory {
        /// Used RAM percent (0–100).
        used_percent: u8,
    },
    /// CPU load above the admission threshold.
    Load {
        /// CPU percent (0–100).
        load_percent: u8,
    },
    /// Free disk space on the project's volume is below the pause line.
    Disk {
        /// Free space percent on that volume (0–100).
        free_percent: u8,
    },
}

/// Parsed progress for a running command.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CommandProgress {
    /// Test-runner progress counters.
    Tests {
        /// Tests that passed.
        passed: u32,
        /// Tests that failed.
        failed: u32,
        /// Tests that were skipped.
        skipped: u32,
        /// Known total, when the runner reports it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        total: Option<u32>,
    },
    /// Build progress (crates/units compiled).
    Build {
        /// Units completed.
        done: u32,
        /// Known total, when the runner reports it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        total: Option<u32>,
    },
}

/// Lifecycle status of a command run.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CommandStatus {
    /// Waiting in the heavy-command queue.
    Queued {
        /// 1-based position in the queue.
        position: u32,
        /// Why admission has not started it yet.
        reason: QueueReason,
    },
    /// Process is running.
    Running {
        /// OS process id when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        pid: Option<u32>,
    },
    /// Process exited (code 0 = success).
    Exited {
        /// Process exit code.
        code: i32,
    },
    /// Could not start, or the runner failed.
    Failed {
        /// Human-readable failure reason.
        message: String,
    },
    /// Running process was killed.
    Killed {
        /// Who requested the kill.
        by: Killer,
        /// Human-readable reason.
        reason: String,
    },
    /// Removed from the queue before start.
    Cancelled {
        /// Who cancelled it.
        by: Killer,
    },
}

/// How the caller waits for completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WaitMode {
    /// Deliver a result prompt when finished.
    Notify,
    /// Caller polls status/output itself.
    Detached,
}

/// One command run on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CommandRun {
    /// Command identifier.
    pub id: CommandId,
    /// Owning project.
    pub project: ProjectId,
    /// Owning agent, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub agent: Option<AgentId>,
    /// How KAS learned about the command.
    pub origin: CommandOrigin,
    /// Argument vector including the program.
    pub argv: Vec<String>,
    /// Absolute working directory.
    pub cwd: String,
    /// Coarse command class.
    pub class: CommandClass,
    /// How the caller waits.
    pub wait: WaitMode,
    /// Current status.
    pub status: CommandStatus,
    /// Latest parsed progress, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub progress: Option<CommandProgress>,
    /// When the run entered the queue.
    pub queued_at: UnixMillis,
    /// When the process started, if it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub started_at: Option<UnixMillis>,
    /// When the run finished, if it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub finished_at: Option<UnixMillis>,
    /// Peak resident memory observed, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub peak_rss_bytes: Option<u64>,
    /// `true` when the run is, or ran, in the light lane beside a heavy command. Else absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub light_lane: Option<bool>,
    /// The task its agent worked on when it started the command, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub task: Option<TaskId>,
    /// The agent's name when the run started, so a removed agent still has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub agent_name: Option<String>,
    /// One line on what the command is for, as its caller wrote it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
}

/// Machine load sample. Percentages are 0–100.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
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
    pub sampled_at: UnixMillis,
}

/// What the daemon does when RAM stays above the act threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MemoryPolicy {
    /// Only warn; never kill.
    Warn,
    /// Daemon stays hands-off; the UI asks the user.
    Ask,
    /// Kill the newest running heavy command (with cool-down).
    Auto,
}

/// Per-device admission and memory-guard settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CommandLimits {
    /// Max concurrent heavy commands.
    pub heavy_cap: u32,
    /// Start heavy only if available RAM percent is at least this.
    pub min_ram_available_percent: u8,
    /// Start heavy only if CPU percent is at most this.
    pub max_cpu_percent: u8,
    /// Act when used RAM percent reaches this.
    pub act_ram_percent: u8,
    /// Behaviour at the act threshold.
    pub memory_policy: MemoryPolicy,
}

/// System load plus queue pressure for UI and `GetSystemLoad`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SystemLoadSnapshot {
    /// Latest load sample.
    pub load: SystemLoad,
    /// Currently running heavy commands.
    pub running_heavy: u32,
    /// Active admission limits.
    pub limits: CommandLimits,
    /// Commands waiting in the heavy queue.
    pub queued: u32,
    /// Commands running in the light lane (0 or 1); absent when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub running_light: Option<u32>,
}
