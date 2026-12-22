//! Deterministic [`DeviceCrypto`] for tests (not real cryptography).

use crate::ports::DeviceCrypto;
use crate::testing::util::lock;
use kas_domain::{ClientKey, PairingCode};
use sha2::{Digest, Sha512};
use std::sync::Mutex;

/// Fake crypto whose "secret" equals its public key; signatures are keyed hashes.
pub struct FakeDeviceCrypto {
    key: ClientKey,
    counter: Mutex<u64>,
}

impl FakeDeviceCrypto {
    /// Creates a fake identity whose public key bytes are all `seed`.
    #[must_use]
    pub fn new(seed: u8) -> Self {
        Self {
            key: ClientKey::from_bytes([seed; 32]),
            counter: Mutex::new(0),
        }
    }

    fn next(&self) -> u64 {
        let mut counter = lock(&self.counter);
        *counter += 1;
        *counter
    }

    fn mac(key: &ClientKey, message: &[u8]) -> [u8; 64] {
        let mut hasher = Sha512::new();
        hasher.update(key.as_bytes());
        hasher.update(message);
        hasher.finalize().into()
    }
}

impl DeviceCrypto for FakeDeviceCrypto {
    fn public_key(&self) -> ClientKey {
        self.key
    }

    fn sign(&self, message: &[u8]) -> [u8; 64] {
        Self::mac(&self.key, message)
    }

    fn verify(&self, key: &ClientKey, message: &[u8], signature: &[u8; 64]) -> bool {
        Self::mac(key, message) == *signature
    }

    fn random_bytes32(&self) -> [u8; 32] {
        let n = self.next();
        let mut hasher = Sha512::new();
        hasher.update(self.key.as_bytes());
        hasher.update(n.to_be_bytes());
        let digest = hasher.finalize();
        let mut out = [0u8; 32];
        out.copy_from_slice(&digest[..32]);
        out
    }

    fn random_code(&self) -> PairingCode {
        let bytes = self.random_bytes32();
        let mut entropy = [0u8; 10];
        entropy.copy_from_slice(&bytes[..10]);
        PairingCode::from_entropy(&entropy)
    }

    fn fingerprint(&self, key: &ClientKey) -> String {
        let text = key.to_b64();
        let groups: Vec<&str> = (0..4).map(|i| &text[i * 4..i * 4 + 4]).collect();
        groups.join("-")
    }
}
