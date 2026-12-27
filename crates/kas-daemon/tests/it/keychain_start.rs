//! What a daemon start asks of the OS keychain, over a counting fake (never the real one).

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::{compose, compose_options};
use kas_app::testing::InMemorySecretStore;
use kas_app::{AppResult, SecretStore};
use kas_domain::{SecretKey, SecretValue};
use kas_runtime::KeychainBundleStore;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Default)]
struct CountingKeychain {
    inner: Arc<InMemorySecretStore>,
    reads: Arc<Mutex<Vec<String>>>,
}

impl CountingKeychain {
    fn take_reads(&self) -> Vec<String> {
        std::mem::take(&mut *self.reads.lock().unwrap())
    }
}

impl SecretStore for CountingKeychain {
    fn get(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        self.reads.lock().unwrap().push(key.as_str().to_owned());
        self.inner.get(key)
    }

    fn set(&self, key: &SecretKey, value: SecretValue) -> AppResult<()> {
        self.inner.set(key, value)
    }

    fn delete(&self, key: &SecretKey) -> AppResult<()> {
        self.inner.delete(key)
    }
}

/// Starts a daemon over `data` and returns what it read once its start work went quiet.
async fn reads_of_one_start(data: &tempfile::TempDir, keychain: &CountingKeychain) -> Vec<String> {
    let mut options = compose_options(data, "token");
    let bundle = KeychainBundleStore::new(keychain.clone(), &data.path().join("secrets"));
    options.secrets = Some(Arc::new(bundle));
    let composed = compose(options).await.expect("compose");
    let mut seen = 0;
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let now = keychain.reads.lock().unwrap().len();
        if now > 0 && now == seen {
            break;
        }
        seen = now;
    }
    drop(composed);
    keychain.take_reads()
}

#[tokio::test]
async fn a_later_start_reads_only_the_vault_item() {
    let data = tempfile::tempdir().expect("data dir");
    let keychain = CountingKeychain::default();
    let first = reads_of_one_start(&data, &keychain).await;
    assert_eq!(first.first().map(String::as_str), Some("vault"));

    let second = reads_of_one_start(&data, &keychain).await;

    assert_eq!(second, ["vault"]);
}
