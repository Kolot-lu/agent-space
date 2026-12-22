//! Device identity, pairing and transports for controlling remote daemons.
//!
//! Owns device identity, pairing and transports used to control remote daemons. UI clients talk
//! to each device through the same API client code path; this crate does not render UI or own
//! local process supervision.

mod connect;
mod crypto;
mod device_id;
mod handshake;
mod keys;
#[cfg(feature = "testing")]
pub mod testing;

pub use connect::{
    ConnectError, DEFAULT_LISTEN, DirectOpener, LinkError, OpenedTransport, Sidecar,
    SidecarOptions, TransportError, TransportOpener,
};
pub use crypto::Ed25519DeviceCrypto;
pub use device_id::{DeviceId, fingerprint};
pub use handshake::{ClientHandshake, HandshakeError};
pub use keys::{DeviceKeys, KeyError};
