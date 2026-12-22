//! [`DeviceCrypto`] over Ed25519 and the system random source.

use crate::device_id::fingerprint;
use crate::keys::DeviceKeys;
use ed25519_dalek::{Signature, VerifyingKey};
use kas_app::DeviceCrypto;
use kas_domain::{ClientKey, PairingCode};

/// Production [`DeviceCrypto`].
pub struct Ed25519DeviceCrypto {
    keys: DeviceKeys,
}

impl Ed25519DeviceCrypto {
    /// Wraps the daemon identity.
    #[must_use]
    pub const fn new(keys: DeviceKeys) -> Self {
        Self { keys }
    }
}

/// Verifies an Ed25519 signature; shared with the client side.
pub(crate) fn verify_signature(key: &ClientKey, message: &[u8], signature: &[u8; 64]) -> bool {
    let Ok(verifying) = VerifyingKey::from_bytes(key.as_bytes()) else {
        return false;
    };
    verifying
        .verify_strict(message, &Signature::from_bytes(signature))
        .is_ok()
}

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    if getrandom::fill(&mut bytes).is_err() {
        // A broken system random source must never yield guessable nonces or codes.
        std::process::abort();
    }
    bytes
}

impl DeviceCrypto for Ed25519DeviceCrypto {
    fn public_key(&self) -> ClientKey {
        self.keys.public_key()
    }

    fn sign(&self, message: &[u8]) -> [u8; 64] {
        self.keys.sign(message)
    }

    fn verify(&self, key: &ClientKey, message: &[u8], signature: &[u8; 64]) -> bool {
        verify_signature(key, message, signature)
    }

    fn random_bytes32(&self) -> [u8; 32] {
        random()
    }

    fn random_code(&self) -> PairingCode {
        PairingCode::from_entropy(&random::<10>())
    }

    fn fingerprint(&self, key: &ClientKey) -> String {
        fingerprint(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_verify_roundtrip_and_tamper_detection() {
        let crypto = Ed25519DeviceCrypto::new(DeviceKeys::from_seed(&[3; 32]));
        let key = crypto.public_key();
        let signature = crypto.sign(b"hello");
        assert!(crypto.verify(&key, b"hello", &signature));
        assert!(!crypto.verify(&key, b"hellp", &signature));
        let other = DeviceKeys::from_seed(&[4; 32]).public_key();
        assert!(!crypto.verify(&other, b"hello", &signature));
    }

    #[test]
    fn nonces_and_codes_differ() {
        let crypto = Ed25519DeviceCrypto::new(DeviceKeys::from_seed(&[3; 32]));
        assert_ne!(crypto.random_bytes32(), crypto.random_bytes32());
        assert_ne!(crypto.random_code(), crypto.random_code());
    }
}
