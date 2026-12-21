//! Runtime-layer errors, mapped to [`kas_app::AppError::Runtime`] at port boundaries.

use kas_app::AppError;
use std::io;
use thiserror::Error;

/// Failures from process supervision or git worktree operations.
#[derive(Debug, Error)]
pub enum RuntimeError {
    /// Operating-system or subprocess IO failure.
    #[error("{context}: {source}")]
    Io {
        /// What was being attempted.
        context: String,
        /// Underlying IO error.
        #[source]
        source: io::Error,
    },
    /// A runtime invariant failed (missing git metadata, unexpected output, …).
    #[error("{0}")]
    Message(String),
}

impl RuntimeError {
    /// Wraps an IO error with a short context string.
    #[must_use]
    pub fn io(context: impl Into<String>, source: io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }

    /// Builds a message-only error.
    #[must_use]
    pub fn message(message: impl Into<String>) -> Self {
        Self::Message(message.into())
    }
}

impl From<RuntimeError> for AppError {
    fn from(value: RuntimeError) -> Self {
        Self::Runtime(value.to_string())
    }
}

impl From<crate::archive::ArchiveError> for RuntimeError {
    fn from(value: crate::archive::ArchiveError) -> Self {
        match value {
            crate::archive::ArchiveError::Io { context, source } => Self::io(context, source),
            other => Self::message(other.to_string()),
        }
    }
}
