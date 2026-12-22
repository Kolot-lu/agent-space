//! Remote device access: pairing codes, the signed handshake, permissions and audit.

mod codes;
mod service;
mod types;

pub use service::RemoteAccessService;
pub use types::{
    Challenge, CreatedCode, DeviceSession, PairAccepted, PairError, RemoteAudit, Unauthorized,
};
