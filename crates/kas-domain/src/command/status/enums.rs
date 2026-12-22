//! Command status enums and related types.

use crate::AgentId;
use serde::{Deserialize, Serialize};

/// How KAS learned about the command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandOrigin {
    /// Started through MCP `run_command`.
    RunCommand,
    /// Started as an ACP client terminal.
    AcpTerminal,
    /// Observed in an agent's process tree without owning stdout.
    Observed,
}

/// Who stopped a command.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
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

/// Short English label for prompts ("the user", "the guard", …).
#[must_use]
pub fn killer_label(by: &Killer) -> &'static str {
    match by {
        Killer::User => "the user",
        Killer::Guard => "the guard",
        Killer::Coordinator(_) => "the coordinator",
        Killer::Agent(_) => "an agent",
    }
}

/// Why a queued command waits (shown in UI and to agents).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum QueueReason {
    /// Heavy-command concurrency cap reached (`running` of `cap`).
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
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
        total: Option<u32>,
    },
    /// Build progress (crates/units compiled).
    Build {
        /// Units completed.
        done: u32,
        /// Known total, when the runner reports it.
        total: Option<u32>,
    },
}

/// Lifecycle status of a command run.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CommandStatus {
    /// Waiting in the heavy-command queue.
    Queued {
        /// 1-based position in the queue (0 before the service assigns one).
        position: u32,
        /// Why admission has not started it yet.
        reason: QueueReason,
    },
    /// Process is running.
    Running {
        /// OS process id when known.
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

/// Commands that move a [`CommandStatus`]; the only way statuses change.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CommandStep {
    /// Update queue position/reason while still queued.
    Requeue {
        /// New queue position.
        position: u32,
        /// New wait reason.
        reason: QueueReason,
    },
    /// Admit a queued command and start it.
    Start {
        /// OS process id when known.
        pid: Option<u32>,
    },
    /// Running process exited.
    Exit {
        /// Process exit code.
        code: i32,
    },
    /// Could not start or runner error (from queued or running).
    Fail {
        /// Human-readable failure reason.
        message: String,
    },
    /// Kill a running process.
    Kill {
        /// Who requested the kill.
        by: Killer,
        /// Human-readable reason.
        reason: String,
    },
    /// Cancel while still queued.
    Cancel {
        /// Who cancelled it.
        by: Killer,
    },
}

/// How the caller waits for completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaitMode {
    /// Return the id at once; deliver a result prompt when finished.
    Notify,
    /// Return the id at once; the caller polls status/output itself.
    Detached,
}
