//! One keychain item for every KAS secret value.
//!
//! The keychain item (`vault`) holds only a random AES-256 key; every value lives in
//! `bundle.bin` next to the file vault, sealed with that key. An unsigned rebuild or update
//! therefore asks for the login password at most once (one item), and the item stays tiny on
//! every OS (Windows Credential Manager caps an item at 2560 bytes).
//!
//! Values stored before the bundle existed sit in per-key keychain items. They are read
//! lazily on the first [`SecretStore::get`] of that key and copied into the bundle; the old
//! item is left alone. [`SecretStore::get_loaded`] never reads them.

use super::cipher::{KEY_LEN, decrypt, encrypt, random_key, write_atomic};
use kas_app::{AppError, AppResult, SecretStore};
use kas_domain::{SecretKey, SecretValue};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

const BUNDLE_FILE: &str = "bundle.bin";
const TEMP_FILE: &str = "bundle.bin.tmp";
const KEY_PREFIX: &str = "kas-vault-key:v1:";

/// Every value in one encrypted file, keyed by one keychain item of `keychain`.
pub struct KeychainBundleStore<P> {
    keychain: P,
    dir: PathBuf,
    state: Mutex<Option<Bundle>>,
    legacy_misses: Mutex<HashSet<String>>,
}

struct Bundle {
    key: [u8; KEY_LEN],
    data: BundleData,
}

#[derive(Default)]
struct BundleData {
    values: BTreeMap<String, String>,
    /// Keys the bundle decides alone (set, deleted or moved): never read from legacy items.
    owned: BTreeSet<String>,
}

impl BundleData {
    /// Stores `value` under `key` and marks the key as owned by the bundle.
    fn put(&mut self, key: &SecretKey, value: &SecretValue) {
        self.values
            .insert(key.as_str().to_owned(), value.expose().to_owned());
        self.owned.insert(key.as_str().to_owned());
    }

    fn to_json(&self) -> Vec<u8> {
        json!({ "values": self.values, "owned": self.owned })
            .to_string()
            .into_bytes()
    }

    fn from_json(bytes: &[u8]) -> Option<Self> {
        let root: Map<String, Value> = serde_json::from_slice(bytes).ok()?;
        let mut data = Self::default();
        if let Some(values) = root.get("values") {
            for (key, value) in values.as_object()? {
                data.values.insert(key.clone(), value.as_str()?.to_owned());
            }
        }
        if let Some(owned) = root.get("owned") {
            for key in owned.as_array()? {
                data.owned.insert(key.as_str()?.to_owned());
            }
        }
        Some(data)
    }
}

impl<P> KeychainBundleStore<P> {
    /// A store over `keychain` with its bundle file in `dir`. Nothing is read until first use.
    #[must_use]
    pub fn new(keychain: P, dir: &Path) -> Self {
        Self {
            keychain,
            dir: dir.to_path_buf(),
            state: Mutex::new(None),
            legacy_misses: Mutex::new(HashSet::new()),
        }
    }

    fn bundle_path(&self) -> PathBuf {
        self.dir.join(BUNDLE_FILE)
    }

    fn save(&self, bundle: &Bundle) -> AppResult<()> {
        let bytes = encrypt(&bundle.key, &bundle.data.to_json())?;
        write_atomic(&self.dir.join(TEMP_FILE), &self.bundle_path(), &bytes)
    }

    fn read_data(&self, key: &[u8; KEY_LEN]) -> AppResult<BundleData> {
        let bytes = match fs::read(self.bundle_path()) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Ok(BundleData::default());
            }
            Err(err) => return Err(storage(format!("read vault bundle: {err}"))),
        };
        let parsed = decrypt(key, &bytes, BUNDLE_FILE).and_then(|plain| {
            BundleData::from_json(&plain)
                .ok_or_else(|| storage("vault bundle contents are not valid".to_owned()))
        });
        match parsed {
            Ok(data) => Ok(data),
            Err(err) => {
                tracing::error!(%err, "secrets: vault bundle unreadable; starting a new one");
                self.set_aside()?;
                Ok(BundleData::default())
            }
        }
    }

    /// Renames an unreadable bundle out of the way instead of overwriting it.
    fn set_aside(&self) -> AppResult<()> {
        let path = self.bundle_path();
        if !path.exists() {
            return Ok(());
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        let aside = self.dir.join(format!("{BUNDLE_FILE}.unreadable-{stamp}"));
        fs::rename(&path, &aside).map_err(|err| storage(format!("set aside vault bundle: {err}")))
    }

    fn missed_before(&self, key: &SecretKey) -> bool {
        lock(&self.legacy_misses).contains(key.as_str())
    }

    fn note_miss(&self, key: &SecretKey) {
        lock(&self.legacy_misses).insert(key.as_str().to_owned());
    }
}

impl<P: SecretStore> KeychainBundleStore<P> {
    fn open(&self) -> AppResult<Bundle> {
        fs::create_dir_all(&self.dir)
            .map_err(|err| storage(format!("create secrets dir: {err}")))?;
        let item = SecretKey::vault_bundle_key();
        if let Some(stored) = self.keychain.get(&item)? {
            let key = parse_key(stored.expose())?;
            let data = self.read_data(&key)?;
            return Ok(Bundle { key, data });
        }
        // No key item: a bundle written under a lost key can never be read again.
        self.set_aside()?;
        let key = random_key()?;
        let value = SecretValue::new(format_key(&key)).map_err(AppError::Domain)?;
        self.keychain.set(&item, value)?;
        Ok(Bundle {
            key,
            data: BundleData::default(),
        })
    }

    fn with_bundle<T>(&self, op: impl FnOnce(&mut Bundle) -> AppResult<T>) -> AppResult<T> {
        let mut guard = lock(&self.state);
        if guard.is_none() {
            *guard = Some(self.open()?);
        }
        let bundle = guard
            .as_mut()
            .ok_or_else(|| storage("vault bundle failed to open".to_owned()))?;
        op(bundle)
    }

    /// Copies a legacy per-key item into the bundle. The old item stays.
    fn adopt_legacy(&self, bundle: &mut Bundle, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        if bundle.data.owned.contains(key.as_str()) || self.missed_before(key) {
            return Ok(None);
        }
        let Some(value) = self.keychain.get(key)? else {
            self.note_miss(key);
            return Ok(None);
        };
        bundle.data.put(key, &value);
        if let Err(err) = self.save(bundle) {
            tracing::warn!(%err, "secrets: could not save a moved keychain value");
        }
        Ok(Some(value))
    }
}

impl<P: SecretStore> SecretStore for KeychainBundleStore<P> {
    fn get(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        self.with_bundle(|bundle| match bundle.data.values.get(key.as_str()) {
            Some(value) => to_value(value).map(Some),
            None => self.adopt_legacy(bundle, key),
        })
    }

    fn get_loaded(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        self.with_bundle(|bundle| {
            bundle
                .data
                .values
                .get(key.as_str())
                .map(|value| to_value(value))
                .transpose()
        })
    }

    fn set(&self, key: &SecretKey, value: SecretValue) -> AppResult<()> {
        self.with_bundle(|bundle| {
            bundle.data.put(key, &value);
            self.save(bundle)
        })
    }

    fn delete(&self, key: &SecretKey) -> AppResult<()> {
        self.with_bundle(|bundle| {
            let removed = bundle.data.values.remove(key.as_str()).is_some();
            let newly_owned = bundle.data.owned.insert(key.as_str().to_owned());
            if removed || newly_owned {
                self.save(bundle)?;
            }
            Ok(())
        })
    }
}

fn to_value(raw: &str) -> AppResult<SecretValue> {
    SecretValue::new(raw.to_owned())
        .map_err(|_| storage("vault bundle entry is not a valid secret".to_owned()))
}

fn format_key(key: &[u8; KEY_LEN]) -> String {
    use std::fmt::Write as _;
    let mut out = KEY_PREFIX.to_owned();
    for byte in key {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn parse_key(stored: &str) -> AppResult<[u8; KEY_LEN]> {
    let invalid = || storage("the keychain vault item is not a KAS vault key".to_owned());
    let hex = stored.strip_prefix(KEY_PREFIX).ok_or_else(invalid)?;
    if hex.len() != KEY_LEN * 2 || !hex.is_ascii() {
        return Err(invalid());
    }
    let mut key = [0u8; KEY_LEN];
    for (index, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).map_err(|_| invalid())?;
    }
    Ok(key)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn storage(message: String) -> AppError {
    AppError::Storage(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_round_trips() {
        let key = [7u8; KEY_LEN];
        assert_eq!(parse_key(&format_key(&key)).expect("parse"), key);
    }

    #[test]
    fn foreign_item_is_rejected() {
        assert!(parse_key("not-a-key").is_err());
        assert!(parse_key(&format!("{KEY_PREFIX}zz")).is_err());
    }
}
