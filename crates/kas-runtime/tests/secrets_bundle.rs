//! One keychain item for every value: bundle file, lazy legacy reads, no OS keychain.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::InMemorySecretStore;
use kas_app::{AppResult, SecretStore};
use kas_domain::{ProviderId, SecretId, SecretKey, SecretValue};
use kas_runtime::KeychainBundleStore;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Fake keychain that counts reads per key.
#[derive(Default)]
struct CountingKeychain {
    inner: InMemorySecretStore,
    reads: Mutex<Vec<String>>,
    writes: AtomicUsize,
    /// Reads of everything but the key item fail, like a denied prompt.
    deny_legacy: std::sync::atomic::AtomicBool,
}

impl CountingKeychain {
    fn reads_of(&self, key: &SecretKey) -> usize {
        self.reads
            .lock()
            .unwrap()
            .iter()
            .filter(|item| item.as_str() == key.as_str())
            .count()
    }
}

#[derive(Clone, Default)]
struct Shared(Arc<CountingKeychain>);

impl SecretStore for Shared {
    fn get(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        self.0.reads.lock().unwrap().push(key.as_str().to_owned());
        if self.0.deny_legacy.load(Ordering::SeqCst) && *key != SecretKey::vault_bundle_key() {
            return Err(kas_app::AppError::Storage("denied".to_owned()));
        }
        self.0.inner.get(key)
    }

    fn set(&self, key: &SecretKey, value: SecretValue) -> AppResult<()> {
        self.0.writes.fetch_add(1, Ordering::SeqCst);
        self.0.inner.set(key, value)
    }

    fn delete(&self, key: &SecretKey) -> AppResult<()> {
        self.0.inner.delete(key)
    }
}

fn value(raw: &str) -> SecretValue {
    SecretValue::new(raw.to_owned()).expect("value")
}

fn api_key() -> SecretKey {
    SecretKey::provider_api_key(&ProviderId::new("claude").expect("id"))
}

fn project_secret() -> SecretKey {
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    let n = NEXT.fetch_add(1, Ordering::SeqCst) as u128;
    SecretKey::for_secret(SecretId::from_uuid(uuid::Uuid::from_u128(n)))
}

fn expose(found: Option<SecretValue>) -> Option<String> {
    found.map(|value| value.expose().to_owned())
}

/// An empty data dir, a keychain and a bundle store over both.
fn fresh() -> (tempfile::TempDir, Shared, KeychainBundleStore<Shared>) {
    let dir = tempfile::tempdir().expect("dir");
    let keychain = Shared::default();
    let store = KeychainBundleStore::new(keychain.clone(), dir.path());
    (dir, keychain, store)
}

/// Like [`fresh`], with one value an older version stored as its own keychain item.
fn with_legacy() -> (
    tempfile::TempDir,
    Shared,
    KeychainBundleStore<Shared>,
    SecretKey,
) {
    let (dir, keychain, store) = fresh();
    let legacy = project_secret();
    keychain
        .0
        .inner
        .set(&legacy, value("LEGACY_VALUE"))
        .expect("seed");
    (dir, keychain, store, legacy)
}

#[test]
fn values_live_in_one_file_and_one_keychain_item() {
    let (dir, keychain, store) = fresh();
    let first = project_secret();
    store.set(&first, value("EXAMPLE_ONE")).expect("set");
    store.set(&api_key(), value("EXAMPLE_TWO")).expect("set");

    assert_eq!(
        keychain.0.writes.load(Ordering::SeqCst),
        1,
        "only the key item"
    );
    assert!(keychain.0.inner.get(&first).expect("get").is_none());
    assert!(dir.path().join("bundle.bin").is_file());
    let raw = std::fs::read(dir.path().join("bundle.bin")).expect("read");
    assert!(
        !String::from_utf8_lossy(&raw).contains("EXAMPLE_ONE"),
        "sealed"
    );

    let reopened = KeychainBundleStore::new(keychain.clone(), dir.path());
    assert_eq!(
        expose(reopened.get(&first).expect("get")).as_deref(),
        Some("EXAMPLE_ONE")
    );
    assert_eq!(
        expose(reopened.get(&api_key()).expect("get")).as_deref(),
        Some("EXAMPLE_TWO")
    );
    assert_eq!(
        keychain.0.reads_of(&SecretKey::vault_bundle_key()),
        2,
        "once per open"
    );
}

#[test]
fn legacy_item_is_read_once_copied_and_kept() {
    let (dir, keychain, store, legacy) = with_legacy();

    assert!(
        store.get_loaded(&legacy).expect("loaded").is_none(),
        "no legacy read"
    );
    assert_eq!(keychain.0.reads_of(&legacy), 0);
    assert_eq!(
        expose(store.get(&legacy).expect("get")).as_deref(),
        Some("LEGACY_VALUE")
    );
    assert_eq!(
        expose(store.get(&legacy).expect("get")).as_deref(),
        Some("LEGACY_VALUE")
    );
    assert_eq!(keychain.0.reads_of(&legacy), 1);
    assert!(
        keychain.0.inner.get(&legacy).expect("get").is_some(),
        "old item kept"
    );

    let reopened = KeychainBundleStore::new(keychain.clone(), dir.path());
    assert_eq!(
        expose(reopened.get_loaded(&legacy).expect("loaded")).as_deref(),
        Some("LEGACY_VALUE")
    );
    assert_eq!(keychain.0.reads_of(&legacy), 1);
}

#[test]
fn legacy_miss_is_remembered() {
    let (_dir, keychain, store) = fresh();
    let missing = project_secret();
    assert!(store.get(&missing).expect("get").is_none());
    assert!(store.get(&missing).expect("get").is_none());
    assert_eq!(keychain.0.reads_of(&missing), 1);
}

#[test]
fn deleted_value_does_not_come_back_from_a_legacy_item() {
    let (dir, keychain, store, legacy) = with_legacy();
    store.delete(&legacy).expect("delete");
    assert!(store.get(&legacy).expect("get").is_none());
    let reopened = KeychainBundleStore::new(keychain.clone(), dir.path());
    assert!(reopened.get(&legacy).expect("get").is_none());
    assert_eq!(keychain.0.reads_of(&legacy), 0);
}

#[test]
fn bundle_under_a_lost_key_is_set_aside() {
    let dir = tempfile::tempdir().expect("dir");
    let keychain = Shared::default();
    let key = project_secret();
    KeychainBundleStore::new(keychain.clone(), dir.path())
        .set(&key, value("OLD"))
        .expect("set");
    keychain
        .0
        .inner
        .delete(&SecretKey::vault_bundle_key())
        .expect("lose key");

    let store = KeychainBundleStore::new(keychain.clone(), dir.path());
    assert!(store.get_loaded(&key).expect("loaded").is_none());
    let aside = std::fs::read_dir(dir.path())
        .expect("list")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().contains("unreadable"))
        .count();
    assert_eq!(aside, 1, "old bundle kept for the user");
    store.set(&key, value("NEW")).expect("set");
    assert_eq!(
        expose(store.get(&key).expect("get")).as_deref(),
        Some("NEW")
    );
}

#[test]
fn start_touches_only_the_vault_item() {
    let (_dir, keychain, store, legacy) = with_legacy();
    store.unlock().expect("unlock");
    store.unlock().expect("unlock again");
    let _ = store.get_loaded(&legacy).expect("loaded");
    let _ = store.contains(&legacy);
    let reads = keychain.0.reads.lock().unwrap().clone();
    assert_eq!(
        reads,
        ["vault"],
        "one keychain read at start, no legacy items"
    );
}

#[test]
fn a_refused_legacy_read_is_not_asked_again() {
    let (_dir, keychain, store, legacy) = with_legacy();
    keychain.0.deny_legacy.store(true, Ordering::SeqCst);
    assert!(store.get(&legacy).is_err());
    assert!(store.get(&legacy).is_err());
    assert_eq!(keychain.0.reads_of(&legacy), 1);
}
