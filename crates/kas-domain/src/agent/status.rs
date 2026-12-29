//! Agent lifecycle state machine.

use crate::{DomainError, ProviderId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Lifecycle status of an agent session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentStatus {
    /// Agent record exists but has not been started.
    Created,
    /// Provider session is being established.
    Starting,
    /// Session is ready and idle between turns.
    Idle,
    /// A turn is in progress.
    Running,
    /// Waiting for a permission decision.
    WaitingPermission,
    /// Blocked on a provider rate/usage limit.
    WaitingLimit {
        /// Provider that hit the limit.
        provider: ProviderId,
        /// Optional reset time reported by the provider.
        resets_at: Option<OffsetDateTime>,
    },
    /// Pause was requested; waiting for the turn to cancel.
    Pausing,
    /// Session is paused with no active turn.
    Paused,
    /// Agent was stopped intentionally.
    Stopped,
    /// Agent failed permanently.
    Failed {
        /// Human-readable failure reason.
        reason: String,
    },
    /// Session closed to free resources; history, provider session id and workspace are kept.
    /// The next prompt or mailbox delivery starts the session again.
    Asleep,
}

/// Commands that drive [`AgentStatus`] transitions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentCommand {
    /// Begin starting the agent (from Created, Stopped, Asleep or Failed).
    Start,
    /// Provider session became ready.
    SessionReady,
    /// A turn started.
    TurnStarted,
    /// A turn finished successfully.
    TurnFinished,
    /// Permission was requested during a turn.
    PermissionRequested,
    /// Pending permission was resolved.
    PermissionResolved,
    /// Provider reported a rate/usage limit.
    LimitHit {
        /// Provider that hit the limit.
        provider: ProviderId,
        /// Optional reset time.
        resets_at: Option<OffsetDateTime>,
    },
    /// The provider limit cleared.
    LimitReset,
    /// Request a pause.
    Pause,
    /// Pause finished (turn cancelled).
    PauseCompleted,
    /// Resume from paused.
    Resume,
    /// Stop the agent.
    Stop,
    /// Fail the agent with a reason.
    Fail {
        /// Failure reason.
        reason: String,
    },
    /// Close the session of an idle agent (Idle → Asleep).
    Sleep,
    /// The session is gone but the agent was not stopped: it sleeps until the next message.
    /// Used when the daemon stops, to start a stopped or failed agent again, and for a
    /// paused agent that goes on without a live session.
    Suspend,
}

impl AgentStatus {
    /// Applies a command, returning the next status or [`DomainError::InvalidTransition`].
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidTransition`] when the command is not allowed.
    pub fn transition(&self, command: AgentCommand) -> Result<Self, DomainError> {
        match (self, command) {
            // `Failed` may start again: its provider process died, but a recorded session can
            // still be resumed (see `AgentService::restart`).
            (
                Self::Created | Self::Stopped | Self::Asleep | Self::Failed { .. },
                AgentCommand::Start,
            ) => Ok(Self::Starting),
            (Self::Idle, AgentCommand::Sleep)
            | (
                Self::Starting
                | Self::Idle
                | Self::Running
                | Self::WaitingPermission
                | Self::Pausing
                | Self::Paused
                | Self::Stopped
                | Self::Failed { .. },
                AgentCommand::Suspend,
            ) => Ok(Self::Asleep),
            // A resumed agent has no turn yet: the prompt that follows starts one.
            (Self::Starting, AgentCommand::SessionReady)
            // A turn that ends takes its unanswered permission request with it.
            | (Self::Running | Self::WaitingPermission, AgentCommand::TurnFinished)
            | (Self::Paused, AgentCommand::Resume) => Ok(Self::Idle),
            (Self::Starting | Self::Idle, AgentCommand::TurnStarted)
            | (Self::WaitingPermission, AgentCommand::PermissionResolved)
            | (Self::WaitingLimit { .. }, AgentCommand::LimitReset) => Ok(Self::Running),
            (Self::Running, AgentCommand::PermissionRequested) => Ok(Self::WaitingPermission),
            (
                Self::Running,
                AgentCommand::LimitHit {
                    provider,
                    resets_at,
                },
            ) => Ok(Self::WaitingLimit {
                provider,
                resets_at,
            }),
            (Self::Running | Self::WaitingPermission, AgentCommand::Pause) => Ok(Self::Pausing),
            (Self::WaitingLimit { .. }, AgentCommand::Pause)
            | (Self::Pausing, AgentCommand::PauseCompleted) => Ok(Self::Paused),
            (from, AgentCommand::Stop) if from.is_stoppable() => Ok(Self::Stopped),
            (from, AgentCommand::Fail { reason }) if from.is_failable() => {
                Ok(Self::Failed { reason })
            }
            (from, command) => Err(DomainError::InvalidTransition {
                machine: "agent",
                from: from.name(),
                command: command.name(),
            }),
        }
    }

    const fn is_stoppable(&self) -> bool {
        !self.is_terminal()
    }

    const fn is_failable(&self) -> bool {
        !matches!(self, Self::Failed { .. })
    }

    /// Stable `snake_case` name used in errors and diagnostics.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Starting => "starting",
            Self::Idle => "idle",
            Self::Running => "running",
            Self::WaitingPermission => "waiting_permission",
            Self::WaitingLimit { .. } => "waiting_limit",
            Self::Pausing => "pausing",
            Self::Paused => "paused",
            Self::Stopped => "stopped",
            Self::Failed { .. } => "failed",
            Self::Asleep => "asleep",
        }
    }

    /// Whether the status is terminal (`Stopped` or `Failed`).
    #[must_use]
    pub const fn is_terminal(&self) -> bool {
        matches!(self, Self::Stopped | Self::Failed { .. })
    }
}

impl AgentCommand {
    /// Stable `snake_case` name used in errors and diagnostics.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::SessionReady => "session_ready",
            Self::TurnStarted => "turn_started",
            Self::TurnFinished => "turn_finished",
            Self::PermissionRequested => "permission_requested",
            Self::PermissionResolved => "permission_resolved",
            Self::LimitHit { .. } => "limit_hit",
            Self::LimitReset => "limit_reset",
            Self::Pause => "pause",
            Self::PauseCompleted => "pause_completed",
            Self::Resume => "resume",
            Self::Stop => "stop",
            Self::Fail { .. } => "fail",
            Self::Sleep => "sleep",
            Self::Suspend => "suspend",
        }
    }
}

#[cfg(test)]
#[rustfmt::skip]
mod tests {
    use super::*;
    use time::OffsetDateTime;

    fn provider() -> ProviderId {
        ProviderId::new("claude").unwrap()
    }

    fn limit(resets_at: Option<OffsetDateTime>) -> AgentStatus {
        AgentStatus::WaitingLimit { provider: provider(), resets_at }
    }

    #[test]
    fn allowed_transitions() {
        let resets = Some(OffsetDateTime::UNIX_EPOCH);
        let cases = [
            (AgentStatus::Created, AgentCommand::Start, AgentStatus::Starting),
            (AgentStatus::Stopped, AgentCommand::Start, AgentStatus::Starting),
            (AgentStatus::Starting, AgentCommand::SessionReady, AgentStatus::Idle),
            (AgentStatus::Starting, AgentCommand::TurnStarted, AgentStatus::Running),
            (AgentStatus::Idle, AgentCommand::TurnStarted, AgentStatus::Running),
            (AgentStatus::Running, AgentCommand::TurnFinished, AgentStatus::Idle),
            (AgentStatus::WaitingPermission, AgentCommand::TurnFinished, AgentStatus::Idle),
            (AgentStatus::Running, AgentCommand::PermissionRequested, AgentStatus::WaitingPermission),
            (AgentStatus::WaitingPermission, AgentCommand::PermissionResolved, AgentStatus::Running),
            (AgentStatus::Running, AgentCommand::LimitHit { provider: provider(), resets_at: resets }, limit(resets)),
            (limit(None), AgentCommand::LimitReset, AgentStatus::Running),
            (AgentStatus::Running, AgentCommand::Pause, AgentStatus::Pausing),
            (AgentStatus::WaitingPermission, AgentCommand::Pause, AgentStatus::Pausing),
            (limit(None), AgentCommand::Pause, AgentStatus::Paused),
            (AgentStatus::Pausing, AgentCommand::PauseCompleted, AgentStatus::Paused),
            (AgentStatus::Paused, AgentCommand::Resume, AgentStatus::Idle),
            (AgentStatus::Paused, AgentCommand::Suspend, AgentStatus::Asleep),
            (AgentStatus::Idle, AgentCommand::Stop, AgentStatus::Stopped),
            (AgentStatus::Running, AgentCommand::Fail { reason: "boom".into() }, AgentStatus::Failed { reason: "boom".into() }),
            (AgentStatus::Stopped, AgentCommand::Fail { reason: "late".into() }, AgentStatus::Failed { reason: "late".into() }),
            (AgentStatus::Idle, AgentCommand::Sleep, AgentStatus::Asleep),
            (AgentStatus::Asleep, AgentCommand::Start, AgentStatus::Starting),
            (AgentStatus::Asleep, AgentCommand::Stop, AgentStatus::Stopped),
            (AgentStatus::Asleep, AgentCommand::Fail { reason: "x".into() }, AgentStatus::Failed { reason: "x".into() }),
        ];
        for (from, command, expected) in cases {
            assert_eq!(from.transition(command).unwrap(), expected);
        }
    }

    #[test]
    fn forbidden_transitions() {
        let failed = AgentStatus::Failed { reason: "x".into() };
        let cases = [
            (AgentStatus::Created, AgentCommand::TurnStarted),
            (AgentStatus::Idle, AgentCommand::Pause),
            (AgentStatus::Stopped, AgentCommand::Stop),
            (failed.clone(), AgentCommand::Fail { reason: "y".into() }),
            (AgentStatus::Paused, AgentCommand::TurnFinished),
            (AgentStatus::Created, AgentCommand::SessionReady),
            (AgentStatus::Idle, AgentCommand::TurnFinished),
            (AgentStatus::Running, AgentCommand::Start),
            (AgentStatus::Paused, AgentCommand::Pause),
            (AgentStatus::Starting, AgentCommand::PauseCompleted),
            (failed, AgentCommand::Stop),
            (AgentStatus::Asleep, AgentCommand::TurnStarted),
            (AgentStatus::Asleep, AgentCommand::Pause),
            (AgentStatus::Asleep, AgentCommand::Resume),
            (AgentStatus::Asleep, AgentCommand::Sleep),
            (AgentStatus::Asleep, AgentCommand::SessionReady),
            (AgentStatus::Running, AgentCommand::Sleep),
            (AgentStatus::WaitingPermission, AgentCommand::Sleep),
            (AgentStatus::Pausing, AgentCommand::Sleep),
            (AgentStatus::Paused, AgentCommand::Sleep),
            (limit(None), AgentCommand::Sleep),
            (AgentStatus::Starting, AgentCommand::Sleep),
        ];
        for (from, command) in &cases {
            assert_eq!(
                from.transition(command.clone()).unwrap_err(),
                DomainError::InvalidTransition {
                    machine: "agent",
                    from: from.name(),
                    command: command.name(),
                },
            );
        }
    }
}
