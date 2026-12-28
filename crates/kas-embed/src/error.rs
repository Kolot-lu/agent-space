//! Crate-private errors mapped to [`kas_app::AppError::Provider`].

use kas_app::{AppError, AppResult};
#[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
use std::path::Path;

/// Failures while loading a model or producing embeddings.
#[derive(Debug, thiserror::Error)]
pub(crate) enum EmbedError {
    /// Local model download, load or inference failed.
    #[error("{0}")]
    Local(String),
    /// HTTP embedding API failed.
    #[error("{0}")]
    Http(String),
}

impl EmbedError {
    /// Maps this error to the application provider error.
    #[must_use]
    pub(crate) fn into_app(self) -> AppError {
        AppError::Provider(self.to_string())
    }
}

/// Builds a local-model error with a short public message.
#[must_use]
pub(crate) fn local_error(message: impl Into<String>) -> EmbedError {
    EmbedError::Local(message.into())
}

/// Builds an HTTP-embedder error with a short public message.
#[must_use]
pub(crate) fn http_error(message: impl Into<String>) -> EmbedError {
    EmbedError::Http(message.into())
}

#[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
/// Replaces the user home directory in `text` so error messages stay short.
#[must_use]
pub(crate) fn redact_home(text: &str) -> String {
    let Some(home) = std::env::var_os("HOME") else {
        return text.to_owned();
    };
    let home = home.to_string_lossy();
    if home.is_empty() {
        return text.to_owned();
    }
    text.replace(home.as_ref(), "~")
}

#[cfg(not(all(target_os = "macos", target_arch = "x86_64")))]
/// Keeps `cache_dir` visible and redacts other home-directory paths.
#[must_use]
pub(crate) fn public_cache_error(cache_dir: &Path, detail: &str) -> String {
    let cache = cache_dir.display().to_string();
    let redacted = redact_home(detail);
    format!("local embedding model failed in cache dir {cache}: {redacted}")
}

/// Converts a crate error into the port result type.
pub(crate) fn into_app_result<T>(result: Result<T, EmbedError>) -> AppResult<T> {
    result.map_err(EmbedError::into_app)
}
