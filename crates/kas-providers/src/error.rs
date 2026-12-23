//! Error types for the providers crate, mapped to [`kas_app::AppError`] at the boundary.

use kas_app::{AppError, AppResult};
use thiserror::Error;

/// Failures inside the ACP client, profiles or process spawn helpers.
#[derive(Debug, Error)]
pub enum ProviderError {
    /// Provider / ACP protocol failure (handshake, prompt, permission, mapping).
    #[error("{0}")]
    Provider(String),
    /// Process spawn, kill or stdio failure.
    #[error("{0}")]
    Runtime(String),
}

impl ProviderError {
    /// Builds a provider-side error.
    #[must_use]
    pub fn provider(message: impl Into<String>) -> Self {
        Self::Provider(message.into())
    }

    /// Builds a runtime-side error.
    #[must_use]
    pub fn runtime(message: impl Into<String>) -> Self {
        Self::Runtime(message.into())
    }
}

impl From<ProviderError> for AppError {
    fn from(value: ProviderError) -> Self {
        match value {
            ProviderError::Provider(message) => Self::Provider(message),
            ProviderError::Runtime(message) => Self::Runtime(message),
        }
    }
}

impl From<AppError> for ProviderError {
    fn from(value: AppError) -> Self {
        match value {
            AppError::Provider(message) => Self::Provider(message),
            other => Self::Runtime(other.to_string()),
        }
    }
}

impl From<agent_client_protocol::Error> for ProviderError {
    fn from(value: agent_client_protocol::Error) -> Self {
        Self::Provider(value.to_string())
    }
}

/// Result alias for this crate; converts to [`AppResult`] via [`From<ProviderError>`].
pub(crate) type ProviderResult<T> = Result<T, ProviderError>;

/// Maps a [`ProviderResult`] into an [`AppResult`].
pub(crate) fn into_app_result<T>(result: ProviderResult<T>) -> AppResult<T> {
    result.map_err(AppError::from)
}
