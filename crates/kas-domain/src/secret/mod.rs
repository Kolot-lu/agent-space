//! Keychain names and values. Values never serialize and never render in `Debug`.

mod audit;
mod dotenv;
mod env_path;
mod meta;
mod names;
mod redact;

use crate::error::DomainError;
use crate::{PendingSecretId, ProviderId, SecretId};
use serde::{Deserialize, Serialize};
use std::fmt::{self, Display, Formatter};

pub use audit::{SecretUse, SecretUseOutcome};
pub use dotenv::{
    DotenvParse, env_label_for_file, is_env_file_name, is_example_env_file, parse_dotenv,
};
pub use env_path::{EnvReadPolicy, is_env_file_name_any_case, is_protected_env_name, slash_path};
pub use meta::{Secret, SecretScope, normalize_description as normalize_secret_description};
pub use names::{SecretEnv, SecretName};
pub use redact::Redactor;

/// One `.env` key proposed for import into the vault (names only, never values).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretImportItem {
    /// Environment-variable name.
    pub name: SecretName,
    /// Human-readable description stored with the secret.
    pub description: String,
}

/// Keychain entry name. Provider API keys use `provider.<id>.api_key`.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SecretKey(String);

impl SecretKey {
    /// Keychain name for a provider's API key (`provider.<id>.api_key`).
    #[must_use]
    pub fn provider_api_key(provider: &ProviderId) -> Self {
        Self(format!("provider.{}.api_key", provider.as_str()))
    }

    /// Keychain name for a project secret (`secret.<uuid>`).
    #[must_use]
    pub fn for_secret(id: SecretId) -> Self {
        Self(format!("secret.{id}"))
    }

    /// Vault name of a proposed value waiting for the user (`secret.pending.<uuid>`).
    #[must_use]
    pub fn pending(slot: PendingSecretId) -> Self {
        Self(format!("secret.pending.{slot}"))
    }

    /// Keychain name of the one item that holds the vault bundle key (`vault`).
    #[must_use]
    pub fn vault_bundle_key() -> Self {
        Self("vault".to_owned())
    }

    /// Returns the keychain entry name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for SecretKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl fmt::Debug for SecretKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("SecretKey").field(&self.0).finish()
    }
}

/// A secret value. `Debug` and `Display` always render `***`.
///
/// There is no `Serialize` impl: the value must not appear in events, DTOs or logs.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretValue(String);

impl SecretValue {
    /// Wraps a non-empty secret.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `value` is empty.
    pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
        let value = value.into();
        if value.is_empty() {
            return Err(DomainError::Invalid {
                field: "secret",
                reason: "must not be empty",
            });
        }
        Ok(Self(value))
    }

    /// Borrows the raw secret for process injection.
    ///
    /// Callers must not log, store or send this string.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl Display for SecretValue {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("***")
    }
}

impl fmt::Debug for SecretValue {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("***")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_api_key_name() {
        let provider = ProviderId::new("claude").expect("provider");
        let key = SecretKey::provider_api_key(&provider);
        assert_eq!(key.as_str(), "provider.claude.api_key");
    }

    #[test]
    fn for_secret_uses_uuid() {
        let id = SecretId::from_uuid(uuid::Uuid::from_u128(7));
        let key = SecretKey::for_secret(id);
        assert_eq!(key.as_str(), format!("secret.{id}"));
    }

    #[test]
    fn secret_value_redacts_debug_and_display() {
        let value = SecretValue::new("super-secret-value").expect("secret");
        let debug = format!("{value:?}");
        let display = format!("{value}");
        assert_eq!(debug, "***");
        assert_eq!(display, "***");
        assert!(!debug.contains("super-secret"));
        assert!(!display.contains("super-secret"));
        assert_eq!(value.expose(), "super-secret-value");
    }

    #[test]
    fn empty_secret_is_rejected() {
        assert!(SecretValue::new("").is_err());
    }
}
