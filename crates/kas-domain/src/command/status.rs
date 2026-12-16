//! Command status machine and related enums.

use crate::{AgentId, DomainError};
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

impl CommandStatus {
    /// Applies a step, returning the next status or [`DomainError::InvalidTransition`].
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidTransition`] when the step is not allowed.
    pub fn transition(&self, step: CommandStep) -> Result<Self, DomainError> {
        match (self, step) {
            (Self::Queued { .. }, CommandStep::Requeue { position, reason }) => {
                Ok(Self::Queued { position, reason })
            }
            (Self::Queued { .. }, CommandStep::Start { pid }) => Ok(Self::Running { pid }),
            (Self::Running { .. }, CommandStep::Exit { code }) => Ok(Self::Exited { code }),
            (Self::Queued { .. } | Self::Running { .. }, CommandStep::Fail { message }) => {
                Ok(Self::Failed { message })
            }
            (Self::Running { .. }, CommandStep::Kill { by, reason }) => {
                Ok(Self::Killed { by, reason })
            }
            (Self::Queued { .. }, CommandStep::Cancel { by }) => Ok(Self::Cancelled { by }),
            (from, step) => Err(DomainError::InvalidTransition {
                machine: "command",
                from: from.name(),
                command: step.name(),
            }),
        }
    }

    /// Whether the status is terminal (`Exited`, `Failed`, `Killed`, or `Cancelled`).
    #[must_use]
    pub const fn is_finished(&self) -> bool {
        matches!(
            self,
            Self::Exited { .. }
                | Self::Failed { .. }
                | Self::Killed { .. }
                | Self::Cancelled { .. }
        )
    }

    /// Stable `snake_case` name used in errors and diagnostics.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Queued { .. } => "queued",
            Self::Running { .. } => "running",
            Self::Exited { .. } => "exited",
            Self::Failed { .. } => "failed",
            Self::Killed { .. } => "killed",
            Self::Cancelled { .. } => "cancelled",
        }
    }
}

impl CommandStep {
    /// Stable `snake_case` name used in errors and diagnostics.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Requeue { .. } => "requeue",
            Self::Start { .. } => "start",
            Self::Exit { .. } => "exit",
            Self::Fail { .. } => "fail",
            Self::Kill { .. } => "kill",
            Self::Cancel { .. } => "cancel",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn agent() -> AgentId {
        AgentId::from_uuid(Uuid::from_u128(1))
    }

    fn queued() -> CommandStatus {
        CommandStatus::Queued {
            position: 1,
            reason: QueueReason::HeavyCap { running: 2, cap: 2 },
        }
    }

    fn running() -> CommandStatus {
        CommandStatus::Running { pid: Some(42) }
    }

    #[test]
    fn allowed_transitions() {
        let cases: &[(CommandStatus, CommandStep, CommandStatus)] = &[
            (
                queued(),
                CommandStep::Requeue {
                    position: 2,
                    reason: QueueReason::Memory { used_percent: 90 },
                },
                CommandStatus::Queued {
                    position: 2,
                    reason: QueueReason::Memory { used_percent: 90 },
                },
            ),
            (
                queued(),
                CommandStep::Start { pid: Some(7) },
                CommandStatus::Running { pid: Some(7) },
            ),
            (
                running(),
                CommandStep::Exit { code: 0 },
                CommandStatus::Exited { code: 0 },
            ),
            (
                queued(),
                CommandStep::Fail {
                    message: "spawn failed".into(),
                },
                CommandStatus::Failed {
                    message: "spawn failed".into(),
                },
            ),
            (
                running(),
                CommandStep::Fail {
                    message: "io error".into(),
                },
                CommandStatus::Failed {
                    message: "io error".into(),
                },
            ),
            (
                running(),
                CommandStep::Kill {
                    by: Killer::User,
                    reason: "too heavy".into(),
                },
                CommandStatus::Killed {
                    by: Killer::User,
                    reason: "too heavy".into(),
                },
            ),
            (
                queued(),
                CommandStep::Cancel { by: Killer::Guard },
                CommandStatus::Cancelled { by: Killer::Guard },
            ),
            (
                queued(),
                CommandStep::Cancel {
                    by: Killer::Coordinator(agent()),
                },
                CommandStatus::Cancelled {
                    by: Killer::Coordinator(agent()),
                },
            ),
            (
                running(),
                CommandStep::Kill {
                    by: Killer::Agent(agent()),
                    reason: "stop".into(),
                },
                CommandStatus::Killed {
                    by: Killer::Agent(agent()),
                    reason: "stop".into(),
                },
            ),
        ];
        for (from, step, expected) in cases {
            assert_eq!(from.transition(step.clone()).unwrap(), *expected);
        }
    }

    #[test]
    fn refused_transitions() {
        let finished = [
            CommandStatus::Exited { code: 0 },
            CommandStatus::Failed {
                message: "x".into(),
            },
            CommandStatus::Killed {
                by: Killer::User,
                reason: "r".into(),
            },
            CommandStatus::Cancelled { by: Killer::User },
        ];
        let steps = [
            CommandStep::Start { pid: None },
            CommandStep::Exit { code: 1 },
            CommandStep::Cancel { by: Killer::User },
            CommandStep::Kill {
                by: Killer::User,
                reason: "x".into(),
            },
            CommandStep::Requeue {
                position: 1,
                reason: QueueReason::Load { load_percent: 99 },
            },
        ];
        for from in &finished {
            for step in &steps {
                assert_eq!(
                    from.transition(step.clone()).unwrap_err(),
                    DomainError::InvalidTransition {
                        machine: "command",
                        from: from.name(),
                        command: step.name(),
                    }
                );
            }
        }
        let err = running()
            .transition(CommandStep::Cancel { by: Killer::User })
            .unwrap_err();
        assert_eq!(
            err,
            DomainError::InvalidTransition {
                machine: "command",
                from: "running",
                command: "cancel",
            }
        );
        let err = queued()
            .transition(CommandStep::Exit { code: 0 })
            .unwrap_err();
        assert_eq!(
            err,
            DomainError::InvalidTransition {
                machine: "command",
                from: "queued",
                command: "exit",
            }
        );
        let err = queued()
            .transition(CommandStep::Kill {
                by: Killer::User,
                reason: "x".into(),
            })
            .unwrap_err();
        assert_eq!(
            err,
            DomainError::InvalidTransition {
                machine: "command",
                from: "queued",
                command: "kill",
            }
        );
    }

    #[test]
    fn is_finished_matches_terminals() {
        assert!(!queued().is_finished());
        assert!(!running().is_finished());
        assert!(CommandStatus::Exited { code: 0 }.is_finished());
        assert!(
            CommandStatus::Failed {
                message: "x".into()
            }
            .is_finished()
        );
        assert!(
            CommandStatus::Killed {
                by: Killer::User,
                reason: "r".into()
            }
            .is_finished()
        );
        assert!(CommandStatus::Cancelled { by: Killer::User }.is_finished());
    }
}
