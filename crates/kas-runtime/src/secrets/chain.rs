//! Keychain-first [`SecretStore`] that falls back to a second store.

use super::keyring::is_no_keychain;
use kas_app::{AppError, AppResult, SecretStore};
use kas_domain::{SecretKey, SecretValue};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};

const BACKEND_UNKNOWN: u8 = 0;
const BACKEND_KEYCHAIN: u8 = 1;
const BACKEND_FILE: u8 = 2;

type FallbackFactory<F> = Box<dyn Fn() -> AppResult<F> + Send + Sync>;

/// Tries `primary` and, only on the specific "no keychain available" error,
/// uses `fallback` for that call and every later call.
///
/// The fallback may be supplied already open ([`Self::new`]) or opened lazily
/// on the first fallback ([`Self::lazy`]). Other primary errors propagate.
/// The fallback choice is logged once; values are never logged.
///
/// The file-vault fallback protects against casual reads and backups, not
/// against a user-level attacker on the same machine.
pub struct SecretStoreChain<P, F> {
    primary: P,
    factory: Option<FallbackFactory<F>>,
    fallback: OnceLock<F>,
    open_lock: Mutex<()>,
    use_fallback: AtomicBool,
    backend: AtomicU8,
}

impl<P, F> SecretStoreChain<P, F> {
    /// Builds a chain with an already-open fallback. Construction does not
    /// read either store.
    #[must_use]
    pub fn new(primary: P, fallback: F) -> Self {
        let cell = OnceLock::new();
        let _ = cell.set(fallback);
        Self {
            primary,
            factory: None,
            fallback: cell,
            open_lock: Mutex::new(()),
            use_fallback: AtomicBool::new(false),
            backend: AtomicU8::new(BACKEND_UNKNOWN),
        }
    }

    /// Builds a chain that opens the fallback on the first "no keychain" error.
    #[must_use]
    pub fn lazy(
        primary: P,
        open_fallback: impl Fn() -> AppResult<F> + Send + Sync + 'static,
    ) -> Self {
        Self {
            primary,
            factory: Some(Box::new(open_fallback)),
            fallback: OnceLock::new(),
            open_lock: Mutex::new(()),
            use_fallback: AtomicBool::new(false),
            backend: AtomicU8::new(BACKEND_UNKNOWN),
        }
    }

    /// Active backend label: `"keychain"`, `"file vault"`, or `"unknown yet"`.
    #[must_use]
    pub fn active_backend(&self) -> &'static str {
        match self.backend.load(Ordering::SeqCst) {
            BACKEND_KEYCHAIN => "keychain",
            BACKEND_FILE => "file vault",
            _ => "unknown yet",
        }
    }

    fn fallback_active(&self) -> bool {
        self.use_fallback.load(Ordering::SeqCst)
    }

    fn mark_keychain(&self) {
        self.backend.store(BACKEND_KEYCHAIN, Ordering::SeqCst);
    }

    fn mark_file_vault(&self) {
        if !self.use_fallback.swap(true, Ordering::SeqCst) {
            tracing::info!("secrets: OS keychain unavailable, using the encrypted file vault");
        }
        self.backend.store(BACKEND_FILE, Ordering::SeqCst);
    }
}

impl<P, F> SecretStoreChain<P, F>
where
    F: SecretStore,
{
    fn fallback_store(&self) -> AppResult<&F> {
        if let Some(store) = self.fallback.get() {
            return Ok(store);
        }
        let _guard = self
            .open_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(store) = self.fallback.get() {
            return Ok(store);
        }
        let factory = self
            .factory
            .as_ref()
            .ok_or_else(|| AppError::Storage("secret fallback is not available".to_owned()))?;
        let store = factory()?;
        let _ = self.fallback.set(store);
        self.fallback
            .get()
            .ok_or_else(|| AppError::Storage("secret fallback failed to open".to_owned()))
    }

    fn use_fallback_for<T>(&self, op: impl FnOnce(&F) -> AppResult<T>) -> AppResult<T> {
        let store = self.fallback_store()?;
        self.mark_file_vault();
        op(store)
    }

    fn on_primary_error<T>(
        &self,
        error: AppError,
        retry: impl FnOnce(&F) -> AppResult<T>,
    ) -> AppResult<T> {
        if is_no_keychain(&error) {
            self.use_fallback_for(retry)
        } else {
            Err(error)
        }
    }
}

impl<P, F> SecretStore for SecretStoreChain<P, F>
where
    P: SecretStore,
    F: SecretStore,
{
    fn get(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        if self.fallback_active() {
            return self.use_fallback_for(|store| store.get(key));
        }
        match self.primary.get(key) {
            Ok(value) => {
                self.mark_keychain();
                Ok(value)
            }
            Err(error) => self.on_primary_error(error, |store| store.get(key)),
        }
    }

    fn get_loaded(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        if self.fallback_active() {
            return self.use_fallback_for(|store| store.get_loaded(key));
        }
        match self.primary.get_loaded(key) {
            Ok(value) => {
                self.mark_keychain();
                Ok(value)
            }
            Err(error) => self.on_primary_error(error, |store| store.get_loaded(key)),
        }
    }

    fn set(&self, key: &SecretKey, value: SecretValue) -> AppResult<()> {
        if self.fallback_active() {
            return self.use_fallback_for(|store| store.set(key, value));
        }
        match self.primary.set(key, value.clone()) {
            Ok(()) => {
                self.mark_keychain();
                Ok(())
            }
            Err(error) => self.on_primary_error(error, |store| store.set(key, value)),
        }
    }

    fn delete(&self, key: &SecretKey) -> AppResult<()> {
        if self.fallback_active() {
            return self.use_fallback_for(|store| store.delete(key));
        }
        match self.primary.delete(key) {
            Ok(()) => {
                self.mark_keychain();
                Ok(())
            }
            Err(error) => self.on_primary_error(error, |store| store.delete(key)),
        }
    }

    fn unlock(&self) -> AppResult<()> {
        if self.fallback_active() {
            return self.use_fallback_for(SecretStore::unlock);
        }
        match self.primary.unlock() {
            Ok(()) => {
                self.mark_keychain();
                Ok(())
            }
            Err(error) => self.on_primary_error(error, SecretStore::unlock),
        }
    }

    /// Never waits: a fallback that is not open yet reads as closed.
    fn is_open(&self) -> bool {
        if self.fallback_active() {
            return self.fallback.get().is_some_and(SecretStore::is_open);
        }
        self.primary.is_open()
    }

    /// Never waits: a fallback that is not open yet reads as unknown.
    fn contains(&self, key: &SecretKey) -> Option<bool> {
        if self.fallback_active() {
            return self.fallback.get().and_then(|store| store.contains(key));
        }
        self.primary.contains(key)
    }
}
