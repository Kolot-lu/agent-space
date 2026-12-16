//! Domain-level errors shared by identifiers, names and state machines.

/// Error returned by domain construction and state transitions.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DomainError {
    /// A value failed validation for the named field.
    #[error("invalid {field}: {reason}")]
    Invalid {
        /// Field that failed validation.
        field: &'static str,
        /// Static reason describing the failure.
        reason: &'static str,
    },
    /// A state machine rejected a command in the current state.
    #[error("{machine} cannot apply `{command}` in state `{from}`")]
    InvalidTransition {
        /// Machine name (`"agent"`, `"task"`, or `"command"`).
        machine: &'static str,
        /// Current state name from `name()`.
        from: &'static str,
        /// Command name from `name()`.
        command: &'static str,
    },
    /// The chosen permission option id is not in the request's options.
    #[error("permission option `{option_id}` is not offered")]
    UnknownPermissionOption {
        /// Option id that was not offered.
        option_id: String,
    },
    /// The permission request was already answered or cancelled.
    #[error("permission request is already resolved")]
    PermissionAlreadyResolved,
}
