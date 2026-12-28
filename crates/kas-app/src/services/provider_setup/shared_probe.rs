//! One running CLI status check per provider, and a count of the changes that make an older
//! result useless.

use crate::ports::{ProviderSetup, ProviderSetupStatus};
use crate::services::{SingleFlight, lock};
use crate::{AppError, AppResult};
use kas_domain::ProviderId;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Sign-ins, installs, key and binary changes made through this daemon, per provider.
#[derive(Default)]
pub(super) struct ProviderChanges(Mutex<HashMap<ProviderId, u64>>);

impl ProviderChanges {
    pub(super) fn note(&self, provider: &ProviderId) {
        *lock(&self.0).entry(provider.clone()).or_default() += 1;
    }

    pub(super) fn count(&self, provider: &ProviderId) -> u64 {
        lock(&self.0).get(provider).copied().unwrap_or_default()
    }
}

/// [`ProviderSetup`] that lets concurrent status callers share one probe.
///
/// A status check starts the provider CLI, so without this every caller starts its own.
pub(super) struct SharedProbe {
    inner: Arc<dyn ProviderSetup>,
    changes: Arc<ProviderChanges>,
    running: SingleFlight<AppResult<ProviderSetupStatus>>,
}

impl SharedProbe {
    pub(super) fn new(inner: Arc<dyn ProviderSetup>, changes: Arc<ProviderChanges>) -> Self {
        Self {
            inner,
            changes,
            running: SingleFlight::default(),
        }
    }
}

#[async_trait::async_trait]
impl ProviderSetup for SharedProbe {
    async fn status(&self, provider: &ProviderId) -> AppResult<ProviderSetupStatus> {
        // A caller that arrives after a change must not get a probe started before it.
        let key = format!("{provider}#{}", self.changes.count(provider));
        let inner = Arc::clone(&self.inner);
        let id = provider.clone();
        self.running
            .run(key, || async move { inner.status(&id).await })
            .await
            .unwrap_or_else(|| {
                Err(AppError::Runtime(format!(
                    "the status check of {provider} stopped"
                )))
            })
    }

    async fn use_binary(
        &self,
        provider: &ProviderId,
        path: PathBuf,
    ) -> AppResult<ProviderSetupStatus> {
        self.inner.use_binary(provider, path).await
    }

    fn lacks_adapter(&self, provider: &ProviderId) -> bool {
        self.inner.lacks_adapter(provider)
    }
}
