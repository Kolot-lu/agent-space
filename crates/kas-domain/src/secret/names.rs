//! Validated secret names and environment labels.

use crate::DomainError;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

/// Env-var style secret name: `^[A-Z_][A-Z0-9_]{0,127}$`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SecretName(String);

impl SecretName {
    /// Validates and wraps the name.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the name fails the pattern.
    pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
        let value = value.into();
        if is_secret_name(&value) {
            Ok(Self(value))
        } else {
            Err(DomainError::Invalid {
                field: "secret name",
                reason: "must match ^[A-Z_][A-Z0-9_]{0,127}$",
            })
        }
    }

    /// Returns the inner string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for SecretName {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl TryFrom<String> for SecretName {
    type Error = DomainError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<SecretName> for String {
    fn from(value: SecretName) -> Self {
        value.0
    }
}

/// Environment label: `^[a-z0-9][a-z0-9-]{0,31}$`. Plain `.env` uses `default`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SecretEnv(String);

impl SecretEnv {
    /// Validates and wraps the label.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the label fails the pattern.
    pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
        let value = value.into();
        if is_secret_env(&value) {
            Ok(Self(value))
        } else {
            Err(DomainError::Invalid {
                field: "secret env",
                reason: "must match ^[a-z0-9][a-z0-9-]{0,31}$",
            })
        }
    }

    /// Label used for a plain `.env` file.
    #[must_use]
    pub fn default_env() -> Self {
        Self("default".to_owned())
    }

    /// Returns the inner string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for SecretEnv {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl TryFrom<String> for SecretEnv {
    type Error = DomainError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<SecretEnv> for String {
    fn from(value: SecretEnv) -> Self {
        value.0
    }
}

fn is_secret_name(value: &str) -> bool {
    is_token(
        value,
        128,
        |ch| ch.is_ascii_uppercase() || ch == '_',
        |ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_',
    )
}

fn is_secret_env(value: &str) -> bool {
    is_token(
        value,
        32,
        |ch| ch.is_ascii_lowercase() || ch.is_ascii_digit(),
        |ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-',
    )
}

fn is_token(
    value: &str,
    max_len: usize,
    first_ok: impl Fn(char) -> bool,
    rest_ok: impl Fn(char) -> bool,
) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first_ok(first) && value.len() <= max_len && chars.all(rest_ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_name_table() {
        assert!(SecretName::new("DATABASE_URL").is_ok());
        assert!(SecretName::new("A").is_ok());
        assert!(SecretName::new("_HIDDEN").is_ok());
        assert!(SecretName::new("A".repeat(128)).is_ok());
        assert!(SecretName::new("").is_err());
        assert!(SecretName::new("lower").is_err());
        assert!(SecretName::new("1START").is_err());
        assert!(SecretName::new("HAS-DASH").is_err());
        assert!(SecretName::new("A".repeat(129)).is_err());
    }

    #[test]
    fn secret_env_table() {
        assert_eq!(SecretEnv::default_env().as_str(), "default");
        assert!(SecretEnv::new("test").is_ok());
        assert!(SecretEnv::new("test-local").is_ok());
        assert!(SecretEnv::new("1").is_ok());
        assert!(SecretEnv::new("a".repeat(32)).is_ok());
        assert!(SecretEnv::new("").is_err());
        assert!(SecretEnv::new("Test").is_err());
        assert!(SecretEnv::new("-bad").is_err());
        assert!(SecretEnv::new("has_under").is_err());
        assert!(SecretEnv::new("a".repeat(33)).is_err());
    }
}
