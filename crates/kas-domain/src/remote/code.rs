//! One-time pairing code.

use crate::DomainError;
use std::fmt;

/// Crockford base32 alphabet (no `I`, `L`, `O`, `U`).
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Number of characters in a pairing code.
const CODE_LEN: usize = 10;

/// Normalized pairing code: 10 uppercase Crockford characters. `Debug` hides the value.
#[derive(Clone, PartialEq, Eq)]
pub struct PairingCode(String);

impl PairingCode {
    /// Normalizes user input (uppercase, drops `-` and spaces) and validates it.
    ///
    /// # Errors
    /// [`DomainError::Invalid`] when the result is not 10 Crockford characters.
    pub fn parse(input: &str) -> Result<Self, DomainError> {
        let normalized: String = input
            .chars()
            .filter(|c| *c != '-' && !c.is_whitespace())
            .map(|c| c.to_ascii_uppercase())
            .collect();
        let valid =
            normalized.len() == CODE_LEN && normalized.bytes().all(|byte| ALPHABET.contains(&byte));
        if !valid {
            return Err(DomainError::Invalid {
                field: "pairing_code",
                reason: "must be 10 Crockford base32 characters",
            });
        }
        Ok(Self(normalized))
    }

    /// Builds a code from random bytes (each byte maps uniformly onto the alphabet).
    #[must_use]
    pub fn from_entropy(bytes: &[u8; CODE_LEN]) -> Self {
        let text = bytes
            .iter()
            .map(|byte| char::from(ALPHABET[usize::from(byte & 31)]))
            .collect();
        Self(text)
    }

    /// Normalized characters without a separator.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Human form `XXXXX-XXXXX`.
    #[must_use]
    pub fn display(&self) -> String {
        let (head, tail) = self.0.split_at(CODE_LEN / 2);
        format!("{head}-{tail}")
    }
}

impl fmt::Debug for PairingCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PairingCode(***)")
    }
}
