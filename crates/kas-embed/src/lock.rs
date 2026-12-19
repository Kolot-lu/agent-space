//! Poison-tolerant mutex locking for embedder state.

use std::sync::{Mutex, MutexGuard};

/// Locks `mutex`, recovering from poison.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}
