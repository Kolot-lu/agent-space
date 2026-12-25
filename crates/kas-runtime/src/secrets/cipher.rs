//! AES-256-GCM sealing and atomic file replacement shared by the secret vault files.
//!
//! Layout: one version byte, a 12-byte nonce, then ciphertext with its 16-byte tag.

use aes_gcm::aead::{Aead, AeadCore, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use kas_app::{AppError, AppResult};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

pub(crate) const KEY_LEN: usize = 32;
const VERSION: u8 = 1;
const NONCE_LEN: usize = 12;
const TAG_LEN: usize = 16;

/// A fresh random key.
pub(crate) fn random_key() -> AppResult<[u8; KEY_LEN]> {
    let mut key = [0u8; KEY_LEN];
    getrandom::fill(&mut key).map_err(|err| storage(format!("generate vault key: {err}")))?;
    Ok(key)
}

/// Seals `plaintext` under `key`.
pub(crate) fn encrypt(key: &[u8; KEY_LEN], plaintext: &[u8]) -> AppResult<Vec<u8>> {
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|_| storage("vault key is not a valid AES-256 key".to_owned()))?;
    let mut nonce_bytes = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce_bytes)
        .map_err(|err| storage(format!("generate vault nonce: {err}")))?;
    let nonce = nonce_from_bytes(&nonce_bytes, "vault")?;
    let ciphertext = cipher
        .encrypt(&nonce, plaintext)
        .map_err(|_| storage("encrypt vault failed".to_owned()))?;
    let mut out = Vec::with_capacity(1 + NONCE_LEN + ciphertext.len());
    out.push(VERSION);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Opens bytes sealed by [`encrypt`]. `label` names the file in error messages.
pub(crate) fn decrypt(key: &[u8; KEY_LEN], bytes: &[u8], label: &str) -> AppResult<Vec<u8>> {
    if bytes.len() < 1 + NONCE_LEN + TAG_LEN {
        return Err(storage(format!("{label} is truncated or corrupted")));
    }
    if bytes[0] != VERSION {
        return Err(storage(format!("{label} has an unsupported version")));
    }
    let nonce = nonce_from_bytes(&bytes[1..=NONCE_LEN], label)?;
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|_| storage("vault key is not a valid AES-256 key".to_owned()))?;
    cipher
        .decrypt(&nonce, &bytes[1 + NONCE_LEN..])
        .map_err(|_| {
            storage(format!(
                "{label} could not be decrypted (corrupt file or wrong key)"
            ))
        })
}

fn nonce_from_bytes(
    bytes: &[u8],
    label: &str,
) -> AppResult<Nonce<<Aes256Gcm as AeadCore>::NonceSize>> {
    bytes
        .try_into()
        .map_err(|_| storage(format!("{label} has an invalid nonce")))
}

/// Writes `bytes` to `temp`, syncs, then renames over `dest`.
pub(crate) fn write_atomic(temp: &Path, dest: &Path, bytes: &[u8]) -> AppResult<()> {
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
    replace_file(temp, dest).map_err(|err| storage(format!("replace vault file: {err}")))
}

fn replace_file(temp: &Path, dest: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        let _ = fs::remove_file(dest);
    }
    fs::rename(temp, dest)
}

fn storage(message: String) -> AppError {
    AppError::Storage(message)
}
