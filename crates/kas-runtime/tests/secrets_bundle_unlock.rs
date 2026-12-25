//! The vault bundle while its keychain read waits on a password prompt: queries never wait,
//! one attempt at a time, and each legacy item is looked up at most once.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::InMemorySecretStore;
use kas_app::{AppError, AppResult, SecretStore};
use kas_domain::{ProviderId, SecretKey, SecretValue};
use kas_runtime::KeychainBundleStore;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Fake keychain whose reads wait until the "prompt" is answered, and can fail once.
#[derive(Default)]
struct PromptKeychain {
    inner: InMemorySecretStore,
    answered: Mutex<bool>,
    wake: Condvar,
    fail_next: Mutex<bool>,
    reads: Mutex<Vec<String>>,
}

impl PromptKeychain {
    fn answer(&self) {
        *self.answered.lock().unwrap() = true;
        self.wake.notify_all();
    }

    fn reads_of(&self, key: &SecretKey) -> usize {
        let reads = self.reads.lock().unwrap();
        reads
            .iter()
            .filter(|item| item.as_str() == key.as_str())
            .count()
    }
}

#[derive(Clone, Default)]
struct Shared(Arc<PromptKeychain>);

impl SecretStore for Shared {
    fn get(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        let mut answered = self.0.answered.lock().unwrap();
        while !*answered {
            answered = self.0.wake.wait(answered).unwrap();
        }
        drop(answered);
        self.0.reads.lock().unwrap().push(key.as_str().to_owned());
        if std::mem::take(&mut *self.0.fail_next.lock().unwrap()) {
            return Err(AppError::Runtime("keychain request failed".to_owned()));
        }
        self.0.inner.get(key)
    }

    fn set(&self, key: &SecretKey, value: SecretValue) -> AppResult<()> {
        self.0.inner.set(key, value)
    }

    fn delete(&self, key: &SecretKey) -> AppResult<()> {
        self.0.inner.delete(key)
    }
}

fn api_key(id: &str) -> SecretKey {
    SecretKey::provider_api_key(&ProviderId::new(id).expect("id"))
}

fn value(raw: &str) -> SecretValue {
    SecretValue::new(raw.to_owned()).expect("value")
}

fn store_over(keychain: &Shared, dir: &tempfile::TempDir) -> Arc<KeychainBundleStore<Shared>> {
    Arc::new(KeychainBundleStore::new(keychain.clone(), dir.path()))
}

/// Starts `unlock` on a thread and returns once that thread is inside the keychain read.
fn unlock_in_background(
    store: &Arc<KeychainBundleStore<Shared>>,
) -> std::thread::JoinHandle<AppResult<()>> {
    let store = Arc::clone(store);
    let handle = std::thread::spawn(move || store.unlock());
    std::thread::sleep(Duration::from_millis(100));
    handle
}

#[test]
fn queries_answer_at_once_while_the_prompt_is_open() {
    let dir = tempfile::tempdir().expect("dir");
    let keychain = Shared::default();
    let store = store_over(&keychain, &dir);
    let opening = unlock_in_background(&store);

    let started = Instant::now();
    assert!(!store.is_open());
    assert_eq!(store.contains(&api_key("claude")), None);
    assert!(
        started.elapsed() < Duration::from_millis(500),
        "never waits"
    );

    keychain.0.answer();
    opening.join().expect("thread").expect("unlock");
    assert!(store.is_open());
    assert_eq!(keychain.0.reads_of(&SecretKey::vault_bundle_key()), 1);
}

#[test]
fn readers_wait_for_the_one_attempt_in_progress() {
    let dir = tempfile::tempdir().expect("dir");
    let keychain = Shared::default();
    let store = store_over(&keychain, &dir);
    let opening = unlock_in_background(&store);
    let reader = {
        let store = Arc::clone(&store);
        std::thread::spawn(move || store.get_loaded(&api_key("claude")))
    };
    std::thread::sleep(Duration::from_millis(100));
    assert!(!reader.is_finished(), "a value read waits for the vault");

    keychain.0.answer();
    opening.join().expect("thread").expect("unlock");
    assert!(reader.join().expect("thread").expect("read").is_none());
    assert_eq!(
        keychain.0.reads_of(&SecretKey::vault_bundle_key()),
        1,
        "the waiting reader did not prompt again"
    );
}

#[test]
fn a_failed_attempt_fails_its_waiters_and_the_next_call_retries() {
    let dir = tempfile::tempdir().expect("dir");
    let keychain = Shared::default();
    *keychain.0.fail_next.lock().unwrap() = true;
    let store = store_over(&keychain, &dir);
    let opening = unlock_in_background(&store);
    let waiter = {
        let store = Arc::clone(&store);
        std::thread::spawn(move || store.unlock())
    };
    std::thread::sleep(Duration::from_millis(100));
    keychain.0.answer();

    assert!(opening.join().expect("thread").is_err());
    assert!(waiter.join().expect("thread").is_err());
    assert!(!store.is_open());
    store.unlock().expect("retry opens");
    assert!(store.is_open());
}

#[test]
fn contains_reports_stored_owned_and_unknown_keys() {
    let dir = tempfile::tempdir().expect("dir");
    let keychain = Shared::default();
    keychain.0.answer();
    let store = store_over(&keychain, &dir);
    store
        .set(&api_key("claude"), value("EXAMPLE_KEY"))
        .expect("set");

    assert_eq!(store.contains(&api_key("claude")), Some(true));
    assert_eq!(
        store.contains(&api_key("cursor")),
        None,
        "may sit in a legacy item"
    );
    assert!(store.get(&api_key("cursor")).expect("get").is_none());
    assert_eq!(store.contains(&api_key("cursor")), Some(false));
    store.delete(&api_key("claude")).expect("delete");
    assert_eq!(store.contains(&api_key("claude")), Some(false));
}

#[test]
fn each_legacy_item_is_looked_up_once_across_starts() {
    let dir = tempfile::tempdir().expect("dir");
    let keychain = Shared::default();
    keychain.0.answer();
    keychain
        .0
        .inner
        .set(&api_key("claude"), value("EXAMPLE_LEGACY"))
        .expect("seed");

    let first = store_over(&keychain, &dir);
    assert!(first.get(&api_key("claude")).expect("get").is_some());
    assert!(first.get(&api_key("cursor")).expect("get").is_none());

    let second = store_over(&keychain, &dir);
    second.unlock().expect("unlock");
    assert_eq!(second.contains(&api_key("claude")), Some(true));
    assert_eq!(second.contains(&api_key("cursor")), Some(false));
    assert!(second.get(&api_key("claude")).expect("get").is_some());
    assert!(second.get(&api_key("cursor")).expect("get").is_none());

    assert_eq!(keychain.0.reads_of(&api_key("claude")), 1);
    assert_eq!(keychain.0.reads_of(&api_key("cursor")), 1);
    assert_eq!(
        keychain.0.reads_of(&SecretKey::vault_bundle_key()),
        2,
        "one keychain read per start"
    );
}
