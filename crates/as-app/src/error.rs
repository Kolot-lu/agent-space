//! Application-layer errors shared by ports and use cases.

use as_domain::DomainError;

/// Errors returned by application ports and services.
#[derive(Debug, thiserror::Error)]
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
}

/// Result alias for application ports and services.
pub type AppResult<T> = Result<T, AppError>;
