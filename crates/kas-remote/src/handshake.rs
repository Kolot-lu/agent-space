//! Client side of the device handshake, used by the sidecar and by tests.

use crate::crypto::verify_signature;
use crate::keys::DeviceKeys;
use kas_domain::{ClientKey, client_message, ct_eq, server_message};

/// Why the client refused to continue the handshake.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HandshakeError {
    /// The daemon presented a key other than the pinned one.
    #[error("daemon key does not match the pinned key")]
    WrongDaemon,
    /// The daemon's signature over our nonce is invalid.
    #[error("daemon signature is invalid")]
    BadSignature,
}

/// One client handshake attempt with a fresh nonce.
pub struct ClientHandshake<'a> {
    keys: &'a DeviceKeys,
    pinned_daemon: ClientKey,
    nonce_c: [u8; 32],
}

impl<'a> ClientHandshake<'a> {
    /// Starts an attempt against the daemon whose key is `pinned_daemon`.
    ///
    /// # Errors
    /// Fails only when the system random source fails.
    pub fn new(keys: &'a DeviceKeys, pinned_daemon: ClientKey) -> Result<Self, getrandom::Error> {
        let mut nonce_c = [0u8; 32];
        getrandom::fill(&mut nonce_c)?;
        Ok(Self::with_nonce(keys, pinned_daemon, nonce_c))
    }

    /// Starts an attempt with a caller-chosen nonce (tests).
    #[must_use]
    pub const fn with_nonce(
        keys: &'a DeviceKeys,
        pinned_daemon: ClientKey,
        nonce_c: [u8; 32],
    ) -> Self {
        Self {
            keys,
            pinned_daemon,
            nonce_c,
        }
    }

    /// Our public key for `DeviceHello`.
    #[must_use]
    pub fn client_key(&self) -> ClientKey {
        self.keys.public_key()
    }

    /// Our nonce for `DeviceHello`.
    #[must_use]
    pub const fn nonce_c(&self) -> [u8; 32] {
        self.nonce_c
    }

    /// Checks `DeviceChallenge` and returns the signature for `DeviceProof`.
    ///
    /// # Errors
    /// [`HandshakeError::WrongDaemon`] when `daemon_key` is not the pinned key, or
    /// [`HandshakeError::BadSignature`] when `sig_s` does not verify.
    pub fn prove(
        &self,
        daemon_key: &ClientKey,
        nonce_s: &[u8; 32],
        sig_s: &[u8; 64],
    ) -> Result<[u8; 64], HandshakeError> {
        if !ct_eq(daemon_key.as_bytes(), self.pinned_daemon.as_bytes()) {
            return Err(HandshakeError::WrongDaemon);
        }
        let expected = server_message(&self.nonce_c, &self.keys.public_key());
        if !verify_signature(daemon_key, &expected, sig_s) {
            return Err(HandshakeError::BadSignature);
        }
        Ok(self.keys.sign(&client_message(nonce_s, daemon_key)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_unpinned_daemon_and_forged_signature() {
        let client = DeviceKeys::from_seed(&[1; 32]);
        let daemon = DeviceKeys::from_seed(&[2; 32]);
        let other = DeviceKeys::from_seed(&[3; 32]);
        let attempt = ClientHandshake::with_nonce(&client, daemon.public_key(), [9; 32]);
        let good = daemon.sign(&server_message(&[9; 32], &client.public_key()));
        let proof = attempt
            .prove(&daemon.public_key(), &[5; 32], &good)
            .expect("proof");
        assert!(verify_signature(
            &client.public_key(),
            &client_message(&[5; 32], &daemon.public_key()),
            &proof
        ));
        let forged = other.sign(&server_message(&[9; 32], &client.public_key()));
        assert_eq!(
            attempt.prove(&other.public_key(), &[5; 32], &forged),
            Err(HandshakeError::WrongDaemon)
        );
        assert_eq!(
            attempt.prove(&daemon.public_key(), &[5; 32], &forged),
            Err(HandshakeError::BadSignature)
        );
    }
}
