//! One keychain item for every KAS secret value.
//!
//! The keychain item (`vault`) holds only a random AES-256 key; every value lives in
//! `bundle.bin` next to the file vault, sealed with that key. An unsigned rebuild or update
//! therefore asks for the login password at most once (one item), and the item stays tiny on
//! every OS (Windows Credential Manager caps an item at 2560 bytes).
//!
//! Reading the key may wait for a password prompt, so it never happens under the lock that
//! [`SecretStore::is_open`] and [`SecretStore::contains`] take: those always answer at once.
//! [`SecretStore::unlock`] (or the first read or write) opens the bundle; callers that arrive
//! while it opens wait for that one attempt.
//!
//! Values stored before the bundle existed sit in per-key keychain items. They are read
//! lazily on the first [`SecretStore::get`] of that key and copied into the bundle; the old
//! item is left alone. A key found missing there is remembered in the bundle, so each legacy
//! item is looked up at most once. A legacy read the keychain refuses (a denied prompt) is
//! not repeated by this process. [`SecretStore::get_loaded`] never reads them.

use super::bundle_data::{BundleData, format_key, parse_key, storage, to_value};
use super::cipher::{KEY_LEN, decrypt, encrypt, random_key, write_atomic};
use kas_app::{AppError, AppResult, SecretStore};
use kas_domain::{SecretKey, SecretValue};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

const BUNDLE_FILE: &str = "bundle.bin";
const TEMP_FILE: &str = "bundle.bin.tmp";

/// What the bundle alone says about a key: `Some(answer)` once it holds or owns the key.
type Decided = Option<Option<SecretValue>>;

/// Every value in one encrypted file, keyed by one keychain item of `keychain`.
pub struct KeychainBundleStore<P> {
    keychain: P,
    dir: PathBuf,
    state: Mutex<Phase>,
    opened: Condvar,
    /// Serializes legacy keychain reads so one item never prompts twice at once, and holds
    /// the keys whose read failed: they are not asked for again.
    legacy: Mutex<BTreeSet<String>>,
}

enum Phase {
    Locked,
    Unlocking,
    Open(Bundle),
}

struct Bundle {
    key: [u8; KEY_LEN],
    data: BundleData,
}

impl<P> KeychainBundleStore<P> {
    /// A store over `keychain` with its bundle file in `dir`. Nothing is read until first use.
    #[must_use]
    pub fn new(keychain: P, dir: &Path) -> Self {
        Self {
            keychain,
            dir: dir.to_path_buf(),
            state: Mutex::new(Phase::Locked),
            opened: Condvar::new(),
            legacy: Mutex::new(BTreeSet::new()),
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

    /// Runs `op` on the open bundle. Never waits: `None` while the bundle is not open.
    fn peek<T>(&self, op: impl FnOnce(&Bundle) -> T) -> Option<T> {
        match &*lock(&self.state) {
            Phase::Open(bundle) => Some(op(bundle)),
            Phase::Locked | Phase::Unlocking => None,
        }
    }
}

impl<P: SecretStore> KeychainBundleStore<P> {
    /// Reads (or creates) the keychain key and the bundle. Called without any lock held.
    fn open_bundle(&self) -> AppResult<Bundle> {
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

    /// Opens the bundle once. A caller that finds an attempt running waits for it and gets an
    /// error if it fails; a caller that finds the bundle locked makes the next attempt.
    fn open_once(&self) -> AppResult<()> {
        let mut guard = lock(&self.state);
        let mut waited = false;
        loop {
            match &*guard {
                Phase::Open(_) => return Ok(()),
                Phase::Unlocking => {
                    waited = true;
                    guard = self
                        .opened
                        .wait(guard)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                Phase::Locked if waited => {
                    return Err(storage("the vault did not open".to_owned()));
                }
                Phase::Locked => break,
            }
        }
        *guard = Phase::Unlocking;
        drop(guard);
        let result = self.open_bundle();
        let mut guard = lock(&self.state);
        let outcome = match result {
            Ok(bundle) => {
                *guard = Phase::Open(bundle);
                Ok(())
            }
            Err(err) => {
                *guard = Phase::Locked;
                Err(err)
            }
        };
        drop(guard);
        self.opened.notify_all();
        outcome
    }

    /// Opens the bundle if needed, then runs `op` on it under the state lock (no keychain I/O).
    fn with_open<T>(&self, op: impl FnOnce(&mut Bundle) -> AppResult<T>) -> AppResult<T> {
        self.open_once()?;
        match &mut *lock(&self.state) {
            Phase::Open(bundle) => op(bundle),
            Phase::Locked | Phase::Unlocking => Err(storage("the vault is not open".to_owned())),
        }
    }

    /// Copies a legacy per-key item into the bundle, or remembers that there is none. The old
    /// item stays. The keychain read runs without the state lock.
    fn adopt_legacy(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        let mut refused = lock(&self.legacy);
        if let Some(decided) = self.with_open(|bundle| decided_in(bundle, key))? {
            return Ok(decided);
        }
        if refused.contains(key.as_str()) {
            return Err(storage(
                "the keychain did not give this value; restart to be asked again".to_owned(),
            ));
        }
        let found = self.keychain.get(key).inspect_err(|_| {
            refused.insert(key.as_str().to_owned());
        })?;
        self.with_open(|bundle| {
            if let Some(decided) = decided_in(bundle, key)? {
                return Ok(decided);
            }
            match &found {
                Some(value) => bundle.data.put(key, value),
                None => {
                    bundle.data.owned.insert(key.as_str().to_owned());
                }
            }
            if let Err(err) = self.save(bundle) {
                tracing::warn!(%err, "secrets: could not save a moved keychain value");
            }
            Ok(found.clone())
        })
    }
}

fn decided_in(bundle: &Bundle, key: &SecretKey) -> AppResult<Decided> {
    if let Some(value) = bundle.data.values.get(key.as_str()) {
        return to_value(value).map(|value| Some(Some(value)));
    }
    if bundle.data.owned.contains(key.as_str()) {
        return Ok(Some(None));
    }
    Ok(None)
}

impl<P: SecretStore> SecretStore for KeychainBundleStore<P> {
    fn get(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        match self.with_open(|bundle| decided_in(bundle, key))? {
            Some(decided) => Ok(decided),
            None => self.adopt_legacy(key),
        }
    }

    fn get_loaded(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        self.with_open(|bundle| {
            bundle
                .data
                .values
                .get(key.as_str())
                .map(|value| to_value(value))
                .transpose()
        })
    }

    fn set(&self, key: &SecretKey, value: SecretValue) -> AppResult<()> {
        self.with_open(|bundle| {
            bundle.data.put(key, &value);
            self.save(bundle)
        })
    }

    fn delete(&self, key: &SecretKey) -> AppResult<()> {
        self.with_open(|bundle| {
            let removed = bundle.data.values.remove(key.as_str()).is_some();
            let newly_owned = bundle.data.owned.insert(key.as_str().to_owned());
            if removed || newly_owned {
                self.save(bundle)?;
            }
            Ok(())
        })
    }

    fn unlock(&self) -> AppResult<()> {
        self.open_once()
    }

    fn is_open(&self) -> bool {
        self.peek(|_| ()).is_some()
    }

    /// `Some(false)` only for a key the bundle owns; a key that may still sit in a legacy
    /// item stays unknown until [`SecretStore::get`] has looked.
    fn contains(&self, key: &SecretKey) -> Option<bool> {
        self.peek(|bundle| {
            if bundle.data.values.contains_key(key.as_str()) {
                Some(true)
            } else if bundle.data.owned.contains(key.as_str()) {
                Some(false)
            } else {
                None
            }
        })
        .flatten()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
