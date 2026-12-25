//! Wraps store ports with secret-redaction decorators.

use kas_app::ports::{EventLog, FeedRepo, MemoryRepo, ReportRepo};
use kas_app::{
    Deps, RedactingEventLog, RedactingFeedRepo, RedactingMemoryRepo, RedactingReportRepo,
    SecretRedaction, SecretStore,
};
use kas_runtime::{
    FileVaultSecretStore, KeychainBundleStore, KeyringSecretStore, SecretStoreChain,
};
use kas_store::Store;
use std::path::Path;
use std::sync::Arc;

/// Vault bundle keyed by one keychain item; encrypted file vault under `<data dir>/secrets`
/// when the OS has no keychain.
pub(crate) fn vault_chain(
    data_dir: &Path,
) -> SecretStoreChain<KeychainBundleStore<KeyringSecretStore>, FileVaultSecretStore> {
    let dir = data_dir.join("secrets");
    let bundle = KeychainBundleStore::new(KeyringSecretStore::new("agent-space"), &dir);
    SecretStoreChain::lazy(bundle, move || FileVaultSecretStore::open(&dir))
}

/// Builds the project redactor cache and installs it on `deps`.
pub(super) fn install(
    deps: &mut Deps,
    store: &Store,
    vault: Arc<dyn SecretStore>,
) -> Arc<SecretRedaction> {
    let redaction =
        SecretRedaction::new(Arc::new(store.secrets()), vault, Arc::clone(&deps.agents));
    redaction.bind_changesets(Arc::new(store.changesets()));
    let _ = deps.redaction.set(Arc::clone(&redaction));
    deps.event_log = Arc::new(RedactingEventLog::new(
        Arc::clone(&deps.event_log),
        Arc::clone(&redaction),
    )) as Arc<dyn EventLog>;
    redaction
}

/// Bound cache, or `None` when compose has not installed one.
pub(super) fn bound(deps: &Deps) -> Option<Arc<SecretRedaction>> {
    deps.redaction.get().cloned()
}

pub(super) fn reports(store: &Store, deps: &Deps) -> Arc<dyn ReportRepo> {
    let inner = Arc::new(store.reports()) as Arc<dyn ReportRepo>;
    match bound(deps) {
        Some(redaction) => Arc::new(RedactingReportRepo::new(inner, redaction)),
        None => inner,
    }
}

pub(super) fn feed(store: &Store, deps: &Deps) -> Arc<dyn FeedRepo> {
    let inner = Arc::new(store.feed()) as Arc<dyn FeedRepo>;
    match bound(deps) {
        Some(redaction) => Arc::new(RedactingFeedRepo::new(inner, redaction)),
        None => inner,
    }
}

pub(super) fn memory(store: &Store, deps: &Deps) -> Arc<dyn MemoryRepo> {
    let inner = Arc::new(store.memory()) as Arc<dyn MemoryRepo>;
    match bound(deps) {
        Some(redaction) => Arc::new(RedactingMemoryRepo::new(inner, redaction)),
        None => inner,
    }
}
