//! Remote device DTOs on the wire.

use crate::ids::UnixMillis;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a paired device may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DevicePermission {
    /// Every command.
    Full,
    /// Read-only commands only.
    ViewOnly,
}

/// Result of an audited command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AuditOutcomeDto {
    /// The command succeeded.
    Ok,
    /// The command failed.
    Error,
}

/// A device that completed pairing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PairedClientDto {
    /// Public key, standard base64 of 32 bytes.
    pub key: String,
    /// Device label.
    pub name: String,
    /// Granted permission.
    pub permission: DevicePermission,
    /// Pairing time.
    pub created_at: UnixMillis,
    /// Last accepted handshake.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_seen: Option<UnixMillis>,
    /// Revocation time when revoked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub revoked_at: Option<UnixMillis>,
}

/// One audited remote command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RemoteAuditDto {
    /// Device public key, standard base64.
    pub client_key: String,
    /// Device label at the time.
    pub client_name: String,
    /// Command variant name (no arguments).
    pub command: String,
    /// When the command finished.
    pub at: UnixMillis,
    /// Result.
    pub outcome: AuditOutcomeDto,
}

/// A fresh one-time pairing code and how to verify the daemon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PairingCodeDto {
    /// Code as `XXXXX-XXXXX`.
    pub code: String,
    /// When the code stops working.
    pub expires_at: UnixMillis,
    /// Permission the paired device will get.
    pub permission: DevicePermission,
    /// Daemon public key, standard base64.
    pub daemon_key: String,
    /// Daemon display name.
    pub daemon_name: String,
    /// Four groups of four characters for a manual check.
    pub fingerprint: String,
    /// `kas://pair?code=…&fp=…` link the app accepts pasted.
    pub link: String,
}
