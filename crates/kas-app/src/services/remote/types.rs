//! Value types returned by [`super::RemoteAccessService`].

use crate::AppError;
use kas_domain::{ClientKey, DevicePermission, DomainError};
use time::OffsetDateTime;

/// Unknown key, revoked key or bad proof. Deliberately carries no detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("unauthorized")]
pub struct Unauthorized;

/// Why a pair attempt failed.
#[derive(Debug, Clone, thiserror::Error)]
pub enum PairError {
    /// Wrong, expired or used code.
    #[error("unauthorized")]
    Unauthorized,
    /// Too many failed attempts in the last hour.
    #[error("too many pairing attempts")]
    RateLimited,
    /// The client name or another field failed validation.
    #[error(transparent)]
    Invalid(#[from] DomainError),
    /// Storage failure.
    #[error(transparent)]
    App(#[from] AppError),
}

/// An authenticated device session: who it is and what it may do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceSession {
    /// Device label.
    pub name: String,
    /// Permission at handshake time.
    pub permission: DevicePermission,
}

/// A new one-time pairing code and what a client needs to verify the daemon.
#[derive(Debug, Clone)]
pub struct CreatedCode {
    /// Code in `XXXXX-XXXXX` form.
    pub code: String,
    /// When the code stops working.
    pub expires_at: OffsetDateTime,
    /// Permission the paired device will get.
    pub permission: DevicePermission,
    /// Daemon public key.
    pub daemon_key: ClientKey,
    /// Human-readable daemon name.
    pub daemon_name: String,
    /// Four groups of four characters for a manual check.
    pub fingerprint: String,
}

/// Result of a successful pairing.
#[derive(Debug, Clone)]
pub struct PairAccepted {
    /// Daemon public key the client pins.
    pub daemon_key: ClientKey,
    /// Daemon display name.
    pub daemon_name: String,
    /// Granted permission.
    pub permission: DevicePermission,
}

/// Server half of the handshake, sent after `DeviceHello`.
#[derive(Debug, Clone)]
pub struct Challenge {
    /// Daemon public key.
    pub daemon_key: ClientKey,
    /// Fresh server nonce.
    pub nonce_s: [u8; 32],
    /// Signature proving the daemon owns `daemon_key`.
    pub sig_s: [u8; 64],
}

/// One command to audit; arguments are never stored.
#[derive(Debug, Clone)]
pub struct RemoteAudit<'a> {
    /// Device that issued the command.
    pub key: ClientKey,
    /// Device label.
    pub name: &'a str,
    /// Command variant name.
    pub command: &'a str,
    /// Whether the command succeeded.
    pub ok: bool,
}
