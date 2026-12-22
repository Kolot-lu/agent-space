//! Application-layer errors shared by ports and use cases.

use kas_domain::{DomainError, ProviderId};

/// Errors returned by application ports and services.
#[derive(Debug, Clone, thiserror::Error)]
pub enum AppError {
    /// A domain invariant or transition failed.
    #[error(transparent)]
    Domain(#[from] DomainError),
    /// The requested entity id does not exist.
    #[error("{entity} `{id}` not found")]
    NotFound {
        /// Entity kind label (for example `"project"`).
        entity: &'static str,
        /// String form of the missing id.
        id: String,
    },
    /// An entity with the same unique key already exists.
    #[error("{entity} `{id}` already exists")]
    AlreadyExists {
        /// Entity kind label (for example `"agent"`).
        entity: &'static str,
        /// String form of the conflicting id.
        id: String,
    },
    /// Persistence backend failure.
    #[error("storage error: {0}")]
    Storage(String),
    /// Agent provider / ACP failure.
    #[error("provider error: {0}")]
    Provider(String),
    /// Process or workspace runtime failure.
    #[error("runtime error: {0}")]
    Runtime(String),
    /// Input or configuration failed a validation rule outside the domain model.
    #[error("{0}")]
    Validation(String),
    /// The agent is already running a turn; retry later or queue the message.
    #[error("{0}")]
    Busy(String),
    /// A create-only operation hit an existing resource (for example a checkpoint number).
    #[error("{0}")]
    Conflict(String),
    /// The operation was cancelled by the user before it finished.
    #[error("{0}")]
    Cancelled(String),
}

/// Result alias for application ports and services.
pub type AppResult<T> = Result<T, AppError>;

/// Validation error when a catalog provider is listed but cannot be used yet.
#[must_use]
pub fn provider_not_supported_yet(id: &ProviderId) -> AppError {
    AppError::Validation(format!("Provider `{id}` is not supported yet"))
}
