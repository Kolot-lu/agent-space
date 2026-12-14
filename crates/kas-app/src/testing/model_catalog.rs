//! Fakes for [`ModelCatalogRepo`] and [`ModelDiscovery`].

use crate::ports::{ModelCatalogRepo, ModelDiscovery, ModelOption, StoredModelCatalog};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::ProviderId;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// In-memory [`ModelCatalogRepo`].
#[derive(Default)]
pub struct FakeModelCatalogRepo {
    catalogs: Mutex<HashMap<String, StoredModelCatalog>>,
}

impl FakeModelCatalogRepo {
    /// Empty repo.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl ModelCatalogRepo for FakeModelCatalogRepo {
    async fn load(&self, provider: &ProviderId) -> AppResult<Option<StoredModelCatalog>> {
        Ok(lock(&self.catalogs).get(provider.as_str()).cloned())
    }

    async fn save(&self, catalog: &StoredModelCatalog) -> AppResult<()> {
        catalog.ensure_non_empty()?;
        lock(&self.catalogs).insert(catalog.provider.as_str().to_owned(), catalog.clone());
        Ok(())
    }
}

/// Configurable [`ModelDiscovery`] for service tests.
#[derive(Default)]
pub struct FakeModelDiscovery {
    models: Mutex<HashMap<String, Vec<ModelOption>>>,
    errors: Mutex<HashMap<String, String>>,
    calls: AtomicUsize,
    /// When set, the next `discover` waits until this notify is signaled (concurrency tests).
    gate: Mutex<Option<tokio::sync::oneshot::Receiver<()>>>,
}

impl FakeModelDiscovery {
    /// Empty discovery (unknown providers error).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the model list returned for `provider`.
    pub fn set_models(&self, provider: &ProviderId, models: Vec<ModelOption>) {
        lock(&self.models).insert(provider.as_str().to_owned(), models);
    }

    /// Forces `discover` for `provider` to fail with a provider error.
    pub fn set_error(&self, provider: &ProviderId, message: impl Into<String>) {
        lock(&self.errors).insert(provider.as_str().to_owned(), message.into());
    }

    /// Number of `discover` calls so far.
    #[must_use]
    pub fn call_count(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    /// Next discover waits until the returned sender is fired (then proceeds).
    pub fn block_next(&self) -> tokio::sync::oneshot::Sender<()> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        *lock(&self.gate) = Some(rx);
        tx
    }
}

#[async_trait::async_trait]
impl ModelDiscovery for FakeModelDiscovery {
    async fn discover(&self, provider: &ProviderId) -> AppResult<Vec<ModelOption>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let gate = lock(&self.gate).take();
        if let Some(rx) = gate {
            let _ = rx.await;
        }
        if let Some(message) = lock(&self.errors).get(provider.as_str()) {
            return Err(AppError::Provider(message.clone()));
        }
        lock(&self.models)
            .get(provider.as_str())
            .cloned()
            .ok_or_else(|| AppError::Provider(format!("no fake models for `{provider}`")))
    }
}
