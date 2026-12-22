//! Device records, transports and link status.

use crate::dto::DevicePermission;
use crate::ids::UnixMillis;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Port a remote daemon listens on unless its owner changed it.
pub const DEFAULT_REMOTE_PORT: u16 = 7420;

const fn default_remote_port() -> u16 {
    DEFAULT_REMOTE_PORT
}

/// How the sidecar reaches a device's daemon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Transport {
    /// An `ssh -L` port forward to the daemon's loopback listener.
    Ssh {
        /// `user@host` (or an ssh config alias).
        target: String,
        /// SSH port when not the default.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        port: Option<u16>,
        /// Private key file passed with `-i`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        identity_file: Option<String>,
        /// Daemon port on the remote machine.
        #[serde(default = "default_remote_port")]
        remote_port: u16,
    },
    /// A direct `ws(s)://host:port` link over a VPN or LAN.
    Direct {
        /// Base URL of the daemon.
        url: String,
    },
    /// An iroh endpoint (not available yet).
    Iroh {
        /// Endpoint id (the daemon public key).
        endpoint_id: String,
        /// Relay URL when not the default.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        relay: Option<String>,
        /// Known socket addresses.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        addrs: Vec<String>,
    },
}

/// The path an established link uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ConnectPath {
    /// SSH port forward.
    Ssh,
    /// Direct WebSocket.
    Direct,
    /// iroh with a direct peer-to-peer path.
    IrohDirect,
    /// iroh through a relay.
    IrohRelayed,
}

/// Link state of one device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum DeviceStatus {
    /// Opening the transport or handshaking.
    Connecting,
    /// Handshake done; pings answered.
    Online {
        /// Path in use.
        path: ConnectPath,
        /// Round trip of the last ping in milliseconds.
        rtt_ms: u32,
    },
    /// Not reachable; the sidecar retries with backoff.
    Offline {
        /// When the link went down.
        since: UnixMillis,
        /// Why, in words safe to show.
        error: String,
    },
    /// The daemon speaks another major protocol version.
    Incompatible {
        /// Daemon version reported in the error, when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        daemon_version: Option<String>,
    },
    /// The daemon refused us (revoked) or presented another key than the pinned one.
    Unauthorized,
}

/// A paired device as stored by the sidecar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceRecord {
    /// Stable id derived from the daemon key.
    pub id: String,
    /// Label chosen by the user.
    pub name: String,
    /// Pinned daemon public key, standard base64 of 32 bytes.
    pub daemon_key: String,
    /// How to reach the daemon.
    pub transport: Transport,
    /// Permission the daemon granted this laptop.
    pub permission: DevicePermission,
    /// When the device was added.
    pub added_at: UnixMillis,
    /// Last successful handshake.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_seen: Option<UnixMillis>,
}
