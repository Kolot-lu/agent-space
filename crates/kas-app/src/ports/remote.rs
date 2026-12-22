//! Ports for remote devices: paired clients, audit rows and the device crypto.

use crate::AppResult;
use kas_domain::{ClientKey, PairedClient, PairingCode, RemoteAuditEntry};
use time::OffsetDateTime;

/// Persistence for [`PairedClient`] rows.
#[async_trait::async_trait]
pub trait PairedClientRepo: Send + Sync {
    /// Inserts the client or replaces the row with the same key.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, client: &PairedClient) -> AppResult<()>;

    /// Loads one client; unknown keys yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, key: &ClientKey) -> AppResult<Option<PairedClient>>;

    /// Lists every client, oldest pairing first.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list(&self) -> AppResult<Vec<PairedClient>>;
}

/// Persistence for [`RemoteAuditEntry`] rows.
#[async_trait::async_trait]
pub trait RemoteAuditRepo: Send + Sync {
    /// Appends one entry.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn append(&self, entry: &RemoteAuditEntry) -> AppResult<()>;

    /// Lists entries newest first, optionally for one client.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list(
        &self,
        limit: u32,
        client: Option<&ClientKey>,
    ) -> AppResult<Vec<RemoteAuditEntry>>;

    /// Deletes entries strictly older than `cutoff`; returns how many were removed.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn prune_before(&self, cutoff: OffsetDateTime) -> AppResult<u32>;
}

/// Cryptography and randomness for the device handshake (Ed25519 in production).
pub trait DeviceCrypto: Send + Sync {
    /// This daemon's public key.
    fn public_key(&self) -> ClientKey;

    /// Signs `message` with this daemon's key.
    fn sign(&self, message: &[u8]) -> [u8; 64];

    /// Verifies `signature` over `message` against `key`.
    fn verify(&self, key: &ClientKey, message: &[u8], signature: &[u8; 64]) -> bool;

    /// Returns 32 fresh random bytes (nonces).
    fn random_bytes32(&self) -> [u8; 32];

    /// Returns a fresh random pairing code.
    fn random_code(&self) -> PairingCode;

    /// Short human-checkable fingerprint of `key` (four groups of four characters).
    fn fingerprint(&self, key: &ClientKey) -> String;
}
