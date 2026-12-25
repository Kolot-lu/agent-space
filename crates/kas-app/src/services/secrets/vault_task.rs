//! Runs secret store calls off the async workers.
//!
//! The vault may wait for the OS keychain (a password prompt) before it answers, so callers in
//! async code never call it on a runtime worker thread.

use crate::ports::SecretStore;
use crate::{AppError, AppResult};
use std::sync::Arc;

/// Runs `op` against `store` on the blocking pool and waits for it without holding a worker.
///
/// # Errors
/// Returns the store's error, or [`AppError::Runtime`] when the task panicked.
pub(crate) async fn off_worker<T, F>(store: &Arc<dyn SecretStore>, op: F) -> AppResult<T>
where
    T: Send + 'static,
    F: FnOnce(&dyn SecretStore) -> AppResult<T> + Send + 'static,
{
    let store = Arc::clone(store);
    tokio::task::spawn_blocking(move || op(store.as_ref()))
        .await
        .map_err(|err| AppError::Runtime(format!("secret store task failed: {err}")))?
}
