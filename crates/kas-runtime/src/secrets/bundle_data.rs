//! What the vault bundle holds, and how its keychain key is written.

use super::cipher::KEY_LEN;
use kas_app::{AppError, AppResult};
use kas_domain::{SecretKey, SecretValue};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const KEY_PREFIX: &str = "kas-vault-key:v1:";

#[derive(Default)]
pub(super) struct BundleData {
    pub(super) values: BTreeMap<String, String>,
    /// Keys the bundle decides alone (set, deleted or moved): never read from legacy items.
    pub(super) owned: BTreeSet<String>,
}

impl BundleData {
    /// Stores `value` under `key` and marks the key as owned by the bundle.
    pub(super) fn put(&mut self, key: &SecretKey, value: &SecretValue) {
        self.values
            .insert(key.as_str().to_owned(), value.expose().to_owned());
        self.owned.insert(key.as_str().to_owned());
    }

    pub(super) fn to_json(&self) -> Vec<u8> {
        json!({ "values": self.values, "owned": self.owned })
            .to_string()
            .into_bytes()
    }

    pub(super) fn from_json(bytes: &[u8]) -> Option<Self> {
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

pub(super) fn to_value(raw: &str) -> AppResult<SecretValue> {
    SecretValue::new(raw.to_owned())
        .map_err(|_| storage("vault bundle entry is not a valid secret".to_owned()))
}

pub(super) fn format_key(key: &[u8; KEY_LEN]) -> String {
    use std::fmt::Write as _;
    let mut out = KEY_PREFIX.to_owned();
    for byte in key {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

pub(super) fn parse_key(stored: &str) -> AppResult<[u8; KEY_LEN]> {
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

pub(super) fn storage(message: String) -> AppError {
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
