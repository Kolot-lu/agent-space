//! Short device identifier and human-checkable fingerprint derived from a public key.

use kas_domain::ClientKey;
use sha2::{Digest, Sha256};
use std::fmt;

const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

/// Crockford base32 (lowercase, no padding) of the first 16 bytes of SHA-256(public key).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DeviceId(String);

impl DeviceId {
    /// Derives the id for `key`.
    #[must_use]
    pub fn from_key(key: &ClientKey) -> Self {
        let digest = Sha256::digest(key.as_bytes());
        Self(base32(&digest[..16]))
    }

    /// The id text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Fingerprint as four groups of four characters, e.g. `ABCD-EFGH-JKMN-PQRS`.
#[must_use]
pub fn fingerprint(key: &ClientKey) -> String {
    let id = DeviceId::from_key(key).0.to_ascii_uppercase();
    let groups: Vec<&str> = (0..4).map(|group| &id[group * 4..group * 4 + 4]).collect();
    groups.join("-")
}

fn base32(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in bytes {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(char::from(ALPHABET[((buffer >> bits) & 31) as usize]));
        }
    }
    if bits > 0 {
        out.push(char::from(ALPHABET[((buffer << (5 - bits)) & 31) as usize]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_id_and_fingerprint_for_a_fixed_key() {
        let key = ClientKey::from_bytes([7; 32]);
        let id = DeviceId::from_key(&key);
        assert_eq!(id.as_str(), "9er6z3je79vhbmg1tnsx1aj26w");
        assert_eq!(fingerprint(&key), "9ER6-Z3JE-79VH-BMG1");
    }

    #[test]
    fn id_is_26_chars_of_the_alphabet() {
        let id = DeviceId::from_key(&ClientKey::from_bytes([1; 32]));
        assert_eq!(id.as_str().len(), 26);
        assert!(id.as_str().bytes().all(|b| ALPHABET.contains(&b)));
    }
}
