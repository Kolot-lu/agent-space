//! Encrypted file vault used when the OS keychain is unavailable.
//!
//! Protects against casual reads and backups, not against a user-level attacker
//! on the same machine (the key file sits next to the ciphertext).

use aes_gcm::aead::{Aead, AeadCore, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use kas_app::{AppError, AppResult, SecretStore};
use kas_domain::{SecretKey, SecretValue};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

const KEY_FILE: &str = "vault.key";
const VAULT_FILE: &str = "vault.bin";
const TEMP_FILE: &str = "vault.bin.tmp";
const VERSION: u8 = 1;
const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 12;
const TAG_LEN: usize = 16;

/// AES-256-GCM secret store backed by `vault.key` and `vault.bin` in one directory.
///
/// The file vault protects against casual reads and backups, not against a
/// user-level attacker on the same machine.
pub struct FileVaultSecretStore {
    dir: PathBuf,
    key: [u8; KEY_LEN],
    lock: Mutex<()>,
}

impl FileVaultSecretStore {
    /// Opens (or creates) a vault in `dir`.
    ///
    /// Missing `vault.bin` is an empty vault. A missing or wrong-length key file
    /// when ciphertext already exists is a storage error.
    ///
    /// # Errors
    /// Returns [`AppError::Storage`] when the directory, key file or existing
    /// ciphertext cannot be prepared. The message never includes a secret value.
    pub fn open(dir: &Path) -> AppResult<Self> {
        fs::create_dir_all(dir).map_err(|err| storage(format!("create secrets dir: {err}")))?;
        let key = load_or_create_key(dir)?;
        Ok(Self {
            dir: dir.to_path_buf(),
            key,
            lock: Mutex::new(()),
        })
    }

    fn vault_path(&self) -> PathBuf {
        self.dir.join(VAULT_FILE)
    }

    fn temp_path(&self) -> PathBuf {
        self.dir.join(TEMP_FILE)
    }

    fn guard(&self) -> MutexGuard<'_, ()> {
        self.lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn load_map(&self) -> AppResult<HashMap<String, String>> {
        let path = self.vault_path();
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(HashMap::new()),
            Err(err) => return Err(storage(format!("read vault: {err}"))),
        };
        decrypt_map(&self.key, &bytes)
    }

    fn save_map(&self, map: &HashMap<String, String>) -> AppResult<()> {
        let bytes = encrypt_map(&self.key, map)?;
        write_atomic(&self.temp_path(), &self.vault_path(), &bytes)
    }
}

impl SecretStore for FileVaultSecretStore {
    fn get(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        let _guard = self.guard();
        let map = self.load_map()?;
        match map.get(key.as_str()) {
            Some(value) => SecretValue::new(value.clone())
                .map(Some)
                .map_err(|_| storage("vault entry is not a valid secret".to_owned())),
            None => Ok(None),
        }
    }

    fn set(&self, key: &SecretKey, value: SecretValue) -> AppResult<()> {
        let _guard = self.guard();
        let mut map = self.load_map()?;
        map.insert(key.as_str().to_owned(), value.expose().to_owned());
        self.save_map(&map)
    }

    fn delete(&self, key: &SecretKey) -> AppResult<()> {
        let _guard = self.guard();
        let mut map = self.load_map()?;
        if map.remove(key.as_str()).is_none() {
            return Ok(());
        }
        self.save_map(&map)
    }
}

fn storage(message: String) -> AppError {
    AppError::Storage(message)
}

fn load_or_create_key(dir: &Path) -> AppResult<[u8; KEY_LEN]> {
    let path = dir.join(KEY_FILE);
    match fs::read(&path) {
        Ok(bytes) => key_from_bytes(&bytes),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            if dir.join(VAULT_FILE).exists() {
                return Err(storage(
                    "vault key file is missing but vault.bin exists".to_owned(),
                ));
            }
            create_key_file(&path)
        }
        Err(err) => Err(storage(format!("read vault key: {err}"))),
    }
}

fn key_from_bytes(bytes: &[u8]) -> AppResult<[u8; KEY_LEN]> {
    bytes
        .try_into()
        .map_err(|_| storage("vault key file has the wrong length".to_owned()))
}

fn create_key_file(path: &Path) -> AppResult<[u8; KEY_LEN]> {
    let mut key = [0u8; KEY_LEN];
    getrandom::fill(&mut key).map_err(|err| storage(format!("generate vault key: {err}")))?;
    write_key_file(path, &key)?;
    Ok(key)
}

fn write_key_file(path: &Path, key: &[u8; KEY_LEN]) -> AppResult<()> {
    let mut file =
        open_key_file(path).map_err(|err| storage(format!("create vault key: {err}")))?;
    file.write_all(key)
        .and_then(|()| file.sync_all())
        .map_err(|err| storage(format!("write vault key: {err}")))
}

fn open_key_file(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn encrypt_map(key: &[u8; KEY_LEN], map: &HashMap<String, String>) -> AppResult<Vec<u8>> {
    let plaintext =
        serde_json::to_vec(map).map_err(|_| storage("encode vault contents failed".to_owned()))?;
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|_| storage("vault key is not a valid AES-256 key".to_owned()))?;
    let mut nonce_bytes = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce_bytes)
        .map_err(|err| storage(format!("generate vault nonce: {err}")))?;
    let nonce = nonce_from_bytes(&nonce_bytes)?;
    let ciphertext = cipher
        .encrypt(&nonce, plaintext.as_ref())
        .map_err(|_| storage("encrypt vault failed".to_owned()))?;
    let mut out = Vec::with_capacity(1 + NONCE_LEN + ciphertext.len());
    out.push(VERSION);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

fn decrypt_map(key: &[u8; KEY_LEN], bytes: &[u8]) -> AppResult<HashMap<String, String>> {
    if bytes.len() < 1 + NONCE_LEN + TAG_LEN {
        return Err(storage("vault.bin is truncated or corrupted".to_owned()));
    }
    if bytes[0] != VERSION {
        return Err(storage("vault.bin has an unsupported version".to_owned()));
    }
    let nonce = nonce_from_bytes(&bytes[1..=NONCE_LEN])?;
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|_| storage("vault key is not a valid AES-256 key".to_owned()))?;
    let plaintext = cipher
        .decrypt(&nonce, &bytes[1 + NONCE_LEN..])
        .map_err(|_| {
            storage("vault.bin could not be decrypted (corrupt file or wrong key)".to_owned())
        })?;
    serde_json::from_slice(&plaintext)
        .map_err(|_| storage("vault.bin contents are not a valid secret map".to_owned()))
}

fn nonce_from_bytes(bytes: &[u8]) -> AppResult<Nonce<<Aes256Gcm as AeadCore>::NonceSize>> {
    bytes
        .try_into()
        .map_err(|_| storage("vault.bin has an invalid nonce".to_owned()))
}

fn write_atomic(temp: &Path, dest: &Path, bytes: &[u8]) -> AppResult<()> {
    let result = write_temp_then_rename(temp, dest, bytes);
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn write_temp_then_rename(temp: &Path, dest: &Path, bytes: &[u8]) -> AppResult<()> {
    let mut file = File::create(temp).map_err(|err| storage(format!("write vault temp: {err}")))?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|err| storage(format!("sync vault temp: {err}")))?;
    replace_file(temp, dest).map_err(|err| storage(format!("replace vault.bin: {err}")))
}

fn replace_file(temp: &Path, dest: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        let _ = fs::remove_file(dest);
    }
    fs::rename(temp, dest)
}
