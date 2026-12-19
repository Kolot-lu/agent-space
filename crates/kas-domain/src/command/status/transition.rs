//! Status transitions for command runs.

use super::enums::{CommandStatus, CommandStep};
use crate::DomainError;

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
