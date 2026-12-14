//! In-memory [`SecretStore`] for tests.

use crate::ports::SecretStore;
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{SecretKey, SecretValue};
use std::collections::HashMap;
use std::sync::Mutex;

/// In-memory secret store. Never touches the OS keychain.
#[derive(Default)]
pub struct InMemorySecretStore {
    values: Mutex<HashMap<String, SecretValue>>,
}

impl InMemorySecretStore {
    /// Empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for InMemorySecretStore {
    fn get(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        Ok(lock(&self.values).get(key.as_str()).cloned())
    }

    fn set(&self, key: &SecretKey, value: SecretValue) -> AppResult<()> {
        lock(&self.values).insert(key.as_str().to_owned(), value);
        Ok(())
    }

    fn delete(&self, key: &SecretKey) -> AppResult<()> {
        lock(&self.values).remove(key.as_str());
        Ok(())
    }
}

/// Secret store that fails every call. Used when a test must not reach the keychain.
#[derive(Debug, Default)]
pub struct RejectingSecretStore;

impl SecretStore for RejectingSecretStore {
    fn get(&self, _key: &SecretKey) -> AppResult<Option<SecretValue>> {
        Err(AppError::Runtime("secret store disabled".into()))
    }

    fn set(&self, _key: &SecretKey, _value: SecretValue) -> AppResult<()> {
        Err(AppError::Runtime("secret store disabled".into()))
    }

    fn delete(&self, _key: &SecretKey) -> AppResult<()> {
        Err(AppError::Runtime("secret store disabled".into()))
    }
}
