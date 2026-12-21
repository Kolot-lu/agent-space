//! Environment and header bindings. Secret values are never stored here.

use crate::{DomainError, SecretId};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// A plain value or a vault secret id. Plain is only for non-secret flags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EnvValue {
    /// Literal value stored with the config.
    Plain {
        /// Non-secret flag value.
        value: String,
    },
    /// Vault secret referenced by id. The value is resolved only at launch.
    Secret {
        /// Secret whose value is injected at launch.
        id: SecretId,
    },
}

/// Whether a binding list is process env or HTTP headers.
#[derive(Clone, Copy)]
pub(super) enum BindingKind {
    /// Stdio environment variables.
    Env,
    /// HTTP headers.
    Header,
}

/// One env var or HTTP header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvBinding {
    name: String,
    value: EnvValue,
}

impl EnvBinding {
    /// Builds an environment binding after checking `[A-Z_][A-Z0-9_]*`.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `name` fails the env pattern.
    pub fn env(name: impl Into<String>, value: EnvValue) -> Result<Self, DomainError> {
        Self::checked(name, value, BindingKind::Env)
    }

    /// Builds a header binding after checking the HTTP token `[A-Za-z0-9-]+`.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `name` is empty or not an HTTP token.
    pub fn header(name: impl Into<String>, value: EnvValue) -> Result<Self, DomainError> {
        Self::checked(name, value, BindingKind::Header)
    }

    /// Environment or header name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Plain value or secret id.
    #[must_use]
    pub fn value(&self) -> &EnvValue {
        &self.value
    }

    fn checked(
        name: impl Into<String>,
        value: EnvValue,
        kind: BindingKind,
    ) -> Result<Self, DomainError> {
        let name = name.into();
        validate_name(kind, &name)?;
        Ok(Self { name, value })
    }
}

pub(super) fn validate_bindings(
    kind: BindingKind,
    bindings: &[EnvBinding],
) -> Result<(), DomainError> {
    let mut seen = HashSet::new();
    for binding in bindings {
        validate_name(kind, binding.name())?;
        if !seen.insert(unique_key(kind, binding.name())) {
            return Err(DomainError::Invalid {
                field: kind.field(),
                reason: "duplicate name",
            });
        }
    }
    Ok(())
}

impl BindingKind {
    fn field(self) -> &'static str {
        match self {
            Self::Env => "env",
            Self::Header => "header",
        }
    }
}

fn unique_key(kind: BindingKind, name: &str) -> String {
    match kind {
        BindingKind::Env => name.to_owned(),
        BindingKind::Header => name.to_ascii_lowercase(),
    }
}

fn validate_name(kind: BindingKind, name: &str) -> Result<(), DomainError> {
    let ok = match kind {
        BindingKind::Env => is_env_name(name),
        BindingKind::Header => is_header_name(name),
    };
    if ok {
        return Ok(());
    }
    Err(DomainError::Invalid {
        field: kind.field(),
        reason: match kind {
            BindingKind::Env => "must match [A-Z_][A-Z0-9_]*",
            BindingKind::Header => "must match [A-Za-z0-9-]+",
        },
    })
}

fn is_env_name(name: &str) -> bool {
    name.as_bytes()
        .first()
        .is_some_and(|b| b.is_ascii_uppercase() || *b == b'_')
        && name
            .bytes()
            .skip(1)
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

fn is_header_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}
