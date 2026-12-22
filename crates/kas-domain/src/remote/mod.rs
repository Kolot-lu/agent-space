//! Remote device identity, pairing codes, permissions and audit entries.

mod audit;
mod client;
mod code;
mod handshake;
mod key;
#[cfg(test)]
mod tests;

pub use audit::{AuditOutcome, RemoteAuditEntry};
pub use client::{DevicePermission, PairedClient, RestorePairedClient};
pub use code::PairingCode;
pub use handshake::{client_message, server_message};
pub use key::{ClientKey, ct_eq};
