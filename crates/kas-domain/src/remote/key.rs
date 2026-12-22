//! Public device key and constant-time comparison.

use crate::DomainError;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use std::fmt;

/// Length in bytes of an Ed25519 public key.
const KEY_LEN: usize = 32;

/// Ed25519 public key of a paired device. `Debug` never prints the bytes.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClientKey([u8; KEY_LEN]);

impl ClientKey {
    /// Wraps raw public-key bytes.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; KEY_LEN]) -> Self {
        Self(bytes)
    }

    /// Raw public-key bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; KEY_LEN] {
        &self.0
    }

    /// Standard base64 of the 32 raw bytes (wire and storage form).
    #[must_use]
    pub fn to_b64(&self) -> String {
        STANDARD.encode(self.0)
    }

    /// Parses the standard base64 form.
    ///
    /// # Errors
    /// [`DomainError::Invalid`] when the text is not base64 of exactly 32 bytes.
    pub fn from_b64(text: &str) -> Result<Self, DomainError> {
        let invalid = || DomainError::Invalid {
            field: "client_key",
            reason: "must be base64 of 32 bytes",
        };
        let bytes = STANDARD.decode(text.trim()).map_err(|_| invalid())?;
        let array: [u8; KEY_LEN] = bytes.try_into().map_err(|_| invalid())?;
        Ok(Self(array))
    }
}

impl fmt::Debug for ClientKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ClientKey(***)")
    }
}

/// Compares two byte strings without an early exit on the first difference.
///
/// Lengths are not secret; a length mismatch returns `false` immediately.
#[must_use]
pub fn ct_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    std::hint::black_box(diff) == 0
}
