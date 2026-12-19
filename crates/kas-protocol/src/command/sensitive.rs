//! API key wrapper on the wire.

use serde::{Deserialize, Serialize};
use std::fmt;
use ts_rs::TS;

/// API key on the wire. `Debug` is always `***`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(type = "string")]
pub struct SensitiveString(String);

impl SensitiveString {
    /// Wraps a secret the client sent. Callers must not log [`Self::as_str`].
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Borrows the raw secret for keychain storage.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SensitiveString {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("***")
    }
}
