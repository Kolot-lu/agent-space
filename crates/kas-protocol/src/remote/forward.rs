//! Port forwards: the records `/control` reports and the header every tunnel stream starts with.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where a forward is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ForwardState {
    /// The local port is being opened.
    Opening,
    /// The local port accepts connections.
    Open,
    /// The forward is gone.
    Closed,
}

/// One forward of a device port to the laptop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ForwardRecord {
    /// Device id.
    pub device: String,
    /// Port on the device.
    pub remote_port: u16,
    /// Port on this laptop's loopback.
    pub local_port: u16,
    /// Current state.
    pub state: ForwardState,
    /// Why the forward is not open, safe to show.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<String>,
}

/// The first line of every tunnel stream: which device port the stream is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForwardHeader {
    /// Port on the device's loopback.
    pub port: u16,
    /// True on the first stream of a new forward, so the daemon audits it once.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub open: bool,
}

/// Longest header line, newline included.
pub const FORWARD_HEADER_LIMIT: usize = 64;

/// The daemon's one-byte answer to a [`ForwardHeader`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForwardStatus {
    /// Bytes flow from now on.
    Ok,
    /// The device may not forward (view-only, or not allowed).
    Refused,
    /// No live agent of the daemon serves that port.
    NotListed,
    /// The daemon could not reach the port.
    DialFailed,
}

impl ForwardStatus {
    /// The byte sent on the wire.
    #[must_use]
    pub const fn byte(self) -> u8 {
        match self {
            Self::Ok => 0,
            Self::Refused => 1,
            Self::NotListed => 2,
            Self::DialFailed => 3,
        }
    }

    /// Reads a wire byte; unknown values count as a refusal.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            0 => Self::Ok,
            2 => Self::NotListed,
            3 => Self::DialFailed,
            _ => Self::Refused,
        }
    }

    /// The text a user may see for a status that is not [`Self::Ok`].
    #[must_use]
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Refused => "the device does not allow forwarding for this computer",
            Self::NotListed => "no running agent on the device serves that port",
            Self::DialFailed => "the device could not reach that port",
        }
    }
}
