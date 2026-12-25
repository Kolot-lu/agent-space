//! Secret store that starts locked, like a vault waiting on a keychain password prompt.

use crate::AppResult;
use crate::ports::SecretStore;
use kas_domain::{SecretKey, SecretValue};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

/// Wraps another store and stays locked until [`Self::answer`] is called. Until then
/// [`SecretStore::unlock`] and every read or write block, while `is_open` and `contains`
/// answer at once. Never touches the OS keychain.
pub struct LockedSecretStore {
    inner: Arc<dyn SecretStore>,
    open: Mutex<bool>,
    wake: Condvar,
    unlocks: AtomicUsize,
}

impl LockedSecretStore {
    /// A locked store over `inner`, which keeps the values.
    #[must_use]
    pub fn over(inner: Arc<dyn SecretStore>) -> Self {
        Self {
            inner,
            open: Mutex::new(false),
            wake: Condvar::new(),
            unlocks: AtomicUsize::new(0),
        }
    }

    /// The user answers the prompt: the store opens and every waiting call goes on.
    pub fn answer(&self) {
        *self.open.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.wake.notify_all();
    }

    /// How many times [`SecretStore::unlock`] was called.
    #[must_use]
    pub fn unlock_calls(&self) -> usize {
        self.unlocks.load(Ordering::SeqCst)
    }

    fn wait_open(&self) {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        while !*open {
            open = self.wake.wait(open).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

impl SecretStore for LockedSecretStore {
    fn get(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        self.wait_open();
        self.inner.get(key)
    }

    fn get_loaded(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        self.wait_open();
        self.inner.get_loaded(key)
    }

    fn set(&self, key: &SecretKey, value: SecretValue) -> AppResult<()> {
        self.wait_open();
        self.inner.set(key, value)
    }

    fn delete(&self, key: &SecretKey) -> AppResult<()> {
        self.wait_open();
        self.inner.delete(key)
    }

    fn unlock(&self) -> AppResult<()> {
        self.unlocks.fetch_add(1, Ordering::SeqCst);
        self.wait_open();
        Ok(())
    }

    fn is_open(&self) -> bool {
        *self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn contains(&self, key: &SecretKey) -> Option<bool> {
        if self.is_open() {
            self.inner.contains(key)
        } else {
            None
        }
    }
}
