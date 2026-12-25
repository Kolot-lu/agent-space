//! Keychain-first secret chain with a lazy file-vault fallback. No OS keychain.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::InMemorySecretStore;
use kas_app::{AppError, AppResult, SecretStore};
use kas_domain::{ProviderId, SecretKey, SecretValue};
use kas_runtime::{FileVaultSecretStore, SecretStoreChain};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

const NO_KEYCHAIN: &str = "This system has no keychain available, so the API key can't be stored.";

fn api_key(provider: &str) -> SecretKey {
    SecretKey::provider_api_key(&ProviderId::new(provider).expect("id"))
}

fn secret(raw: &str) -> SecretValue {
    SecretValue::new(raw.to_owned()).expect("value")
}

fn lazy_vault_chain<P: SecretStore>(
    primary: P,
    secrets_dir: PathBuf,
) -> SecretStoreChain<P, FileVaultSecretStore> {
    SecretStoreChain::lazy(primary, move || FileVaultSecretStore::open(&secrets_dir))
}

struct UnavailableStore;

impl SecretStore for UnavailableStore {
    fn get(&self, _key: &SecretKey) -> AppResult<Option<SecretValue>> {
        Err(AppError::Runtime(NO_KEYCHAIN.to_owned()))
    }

    fn set(&self, _key: &SecretKey, _value: SecretValue) -> AppResult<()> {
        Err(AppError::Runtime(NO_KEYCHAIN.to_owned()))
    }

    fn delete(&self, _key: &SecretKey) -> AppResult<()> {
        Err(AppError::Runtime(NO_KEYCHAIN.to_owned()))
    }
}

struct FailingStore;

impl SecretStore for FailingStore {
    fn get(&self, _key: &SecretKey) -> AppResult<Option<SecretValue>> {
        Err(AppError::Runtime(
            "keychain request failed (ambiguous entry)".into(),
        ))
    }

    fn set(&self, _key: &SecretKey, _value: SecretValue) -> AppResult<()> {
        Err(AppError::Runtime(
            "keychain request failed (ambiguous entry)".into(),
        ))
    }

    fn delete(&self, _key: &SecretKey) -> AppResult<()> {
        Err(AppError::Runtime(
            "keychain request failed (ambiguous entry)".into(),
        ))
    }
}

struct UnavailableThenOk {
    calls: std::sync::Arc<AtomicUsize>,
    inner: InMemorySecretStore,
}

impl UnavailableThenOk {
    fn new() -> (Self, std::sync::Arc<AtomicUsize>) {
        let calls = std::sync::Arc::new(AtomicUsize::new(0));
        (
            Self {
                calls: std::sync::Arc::clone(&calls),
                inner: InMemorySecretStore::new(),
            },
            calls,
        )
    }

    fn fail_first(&self) -> bool {
        self.calls.fetch_add(1, Ordering::SeqCst) == 0
    }
}

impl SecretStore for UnavailableThenOk {
    fn get(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        if self.fail_first() {
            return Err(AppError::Runtime(NO_KEYCHAIN.to_owned()));
        }
        self.inner.get(key)
    }

    fn set(&self, key: &SecretKey, value: SecretValue) -> AppResult<()> {
        if self.fail_first() {
            return Err(AppError::Runtime(NO_KEYCHAIN.to_owned()));
        }
        self.inner.set(key, value)
    }

    fn delete(&self, key: &SecretKey) -> AppResult<()> {
        if self.fail_first() {
            return Err(AppError::Runtime(NO_KEYCHAIN.to_owned()));
        }
        self.inner.delete(key)
    }
}

#[test]
fn chain_uses_keychain_and_does_not_create_secrets_dir() {
    let dir = tempfile::tempdir().expect("temp");
    let secrets = dir.path().join("secrets");
    let chain = lazy_vault_chain(InMemorySecretStore::new(), secrets.clone());
    let key = api_key("claude");
    assert_eq!(chain.active_backend(), "unknown yet");
    chain.set(&key, secret("from-keychain")).expect("set");
    assert_eq!(
        chain.get(&key).expect("get").expect("present").expose(),
        "from-keychain"
    );
    assert_eq!(chain.active_backend(), "keychain");
    assert!(!secrets.exists());
}

#[test]
fn chain_first_fallback_creates_secrets_dir() {
    let dir = tempfile::tempdir().expect("temp");
    let secrets = dir.path().join("secrets");
    assert!(!secrets.exists());
    let chain = lazy_vault_chain(UnavailableStore, secrets.clone());
    chain
        .set(&api_key("claude"), secret("from-file"))
        .expect("set");
    assert!(secrets.join("vault.key").exists());
    assert_eq!(chain.active_backend(), "file vault");
}

#[test]
fn chain_falls_back_and_stays_on_file() {
    let dir = tempfile::tempdir().expect("temp");
    let secrets = dir.path().join("secrets");
    let chain = lazy_vault_chain(UnavailableStore, secrets.clone());
    let key = api_key("claude");
    chain.set(&key, secret("from-file")).expect("set");
    assert!(secrets.join("vault.bin").exists());
    assert_eq!(
        chain.get(&key).expect("get").expect("present").expose(),
        "from-file"
    );
    chain.delete(&key).expect("delete");
    assert!(chain.get(&key).expect("cleared").is_none());
}

#[test]
fn chain_later_calls_stay_on_file_even_if_keychain_recovers() {
    let (primary, calls) = UnavailableThenOk::new();
    let fallback = InMemorySecretStore::new();
    let chain = SecretStoreChain::new(primary, fallback);
    let key = api_key("claude");
    chain.set(&key, secret("kept-on-file")).expect("set");
    let calls_after_fallback = calls.load(Ordering::SeqCst);
    assert_eq!(
        chain.get(&key).expect("get").expect("present").expose(),
        "kept-on-file"
    );
    assert_eq!(calls.load(Ordering::SeqCst), calls_after_fallback);
}

#[test]
fn chain_propagates_other_keychain_errors() {
    let dir = tempfile::tempdir().expect("temp");
    let secrets = dir.path().join("secrets");
    let chain = lazy_vault_chain(FailingStore, secrets.clone());
    let key = api_key("claude");
    let err = chain.set(&key, secret("nope")).expect_err("propagate");
    assert!(matches!(err, AppError::Runtime(message) if message.contains("ambiguous")));
    assert!(!secrets.exists());
    let err = chain.get(&key).expect_err("propagate get");
    assert!(matches!(err, AppError::Runtime(message) if message.contains("ambiguous")));
}

#[test]
fn chain_unlock_falls_back_when_the_bundle_has_no_keychain() {
    let dir = tempfile::tempdir().expect("temp");
    let secrets = dir.path().join("secrets");
    let bundle = kas_runtime::KeychainBundleStore::new(UnavailableStore, &secrets);
    let chain = lazy_vault_chain(bundle, secrets.clone());
    assert!(!chain.is_open());
    assert_eq!(chain.contains(&api_key("claude")), None);
    chain.unlock().expect("unlock");
    assert!(chain.is_open());
    assert_eq!(chain.active_backend(), "file vault");
    assert_eq!(chain.contains(&api_key("claude")), Some(false));
}
