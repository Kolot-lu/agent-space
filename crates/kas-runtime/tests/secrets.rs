//! File vault round-trip, persistence and corruption. No OS keychain is used.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{AppError, SecretStore};
use kas_domain::{ProviderId, SecretKey, SecretValue};
use kas_runtime::FileVaultSecretStore;
use std::fs;
use std::path::{Path, PathBuf};

const DISTINCTIVE: &str = "vault-secret-UNIQUE-9f3a7c2e";

fn provider_key(name: &str) -> SecretKey {
    let provider = ProviderId::new(name).expect("provider");
    SecretKey::provider_api_key(&provider)
}

fn value(text: &str) -> SecretValue {
    SecretValue::new(text).expect("secret")
}

fn open_vault() -> (tempfile::TempDir, FileVaultSecretStore) {
    let dir = tempfile::tempdir().expect("temp");
    let store = FileVaultSecretStore::open(dir.path()).expect("open vault");
    (dir, store)
}

fn leftover_temps(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .expect("read dir")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name == "vault.bin.tmp")
        })
        .collect()
}

#[test]
fn vault_round_trip_set_get_delete() {
    let (_dir, store) = open_vault();
    let key = provider_key("claude");
    assert!(store.get(&key).expect("missing").is_none());
    store.set(&key, value("placeholder-one")).expect("set");
    let got = store.get(&key).expect("get").expect("present");
    assert_eq!(got.expose(), "placeholder-one");
    store.delete(&key).expect("delete");
    assert!(store.get(&key).expect("cleared").is_none());
    store.delete(&key).expect("delete missing");
}

#[test]
fn vault_overwrite_and_two_keys() {
    let (_dir, store) = open_vault();
    let first = provider_key("claude");
    let second = provider_key("cursor");
    store.set(&first, value("one")).expect("set first");
    store.set(&second, value("two")).expect("set second");
    store.set(&first, value("one-updated")).expect("overwrite");
    assert_eq!(
        store
            .get(&first)
            .expect("get first")
            .expect("present")
            .expose(),
        "one-updated"
    );
    assert_eq!(
        store
            .get(&second)
            .expect("get second")
            .expect("present")
            .expose(),
        "two"
    );
}

#[test]
fn vault_persists_across_reopen() {
    let dir = tempfile::tempdir().expect("temp");
    let key = provider_key("claude");
    {
        let store = FileVaultSecretStore::open(dir.path()).expect("open");
        store.set(&key, value("persisted")).expect("set");
    }
    let store = FileVaultSecretStore::open(dir.path()).expect("reopen");
    assert_eq!(
        store.get(&key).expect("get").expect("present").expose(),
        "persisted"
    );
}

#[test]
fn vault_corrupted_bin_is_storage_error() {
    let (dir, store) = open_vault();
    let key = provider_key("claude");
    store.set(&key, value("placeholder")).expect("set");
    fs::write(dir.path().join("vault.bin"), b"not-a-vault").expect("corrupt");
    let err = store.get(&key).expect_err("corrupt");
    assert!(matches!(err, AppError::Storage(_)));
    assert!(!format!("{err}").contains("placeholder"));
}

#[test]
fn vault_wrong_key_file_is_error() {
    let dir = tempfile::tempdir().expect("temp");
    let key = provider_key("claude");
    {
        let store = FileVaultSecretStore::open(dir.path()).expect("open");
        store.set(&key, value(DISTINCTIVE)).expect("set");
    }
    fs::write(dir.path().join("vault.key"), [7u8; 32]).expect("wrong key");
    let store = FileVaultSecretStore::open(dir.path()).expect("reopen");
    let err = store.get(&key).expect_err("wrong key");
    assert!(matches!(err, AppError::Storage(_)));
    assert!(!format!("{err}").contains(DISTINCTIVE));
}

#[test]
fn vault_write_leaves_no_temp_file() {
    let (dir, store) = open_vault();
    store
        .set(&provider_key("claude"), value("placeholder"))
        .expect("set");
    assert_eq!(leftover_temps(dir.path()), [] as [std::path::PathBuf; 0]);
}

#[cfg(unix)]
#[test]
fn vault_key_file_mode_is_0600() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, _store) = open_vault();
    let mode = fs::metadata(dir.path().join("vault.key"))
        .expect("key metadata")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn vault_bin_does_not_contain_plaintext_value() {
    let (dir, store) = open_vault();
    store
        .set(&provider_key("claude"), value(DISTINCTIVE))
        .expect("set");
    let bytes = fs::read(dir.path().join("vault.bin")).expect("vault.bin");
    assert!(
        !bytes
            .windows(DISTINCTIVE.len())
            .any(|window| window == DISTINCTIVE.as_bytes())
    );
}
