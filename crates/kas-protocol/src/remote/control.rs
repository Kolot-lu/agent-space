//! Frames of the sidecar `/control` WebSocket.

use super::device::{DeviceRecord, DeviceStatus, Transport};
use super::forward::ForwardRecord;
use crate::command::SensitiveString;
use crate::error::ApiError;
use crate::ids::RequestId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Frame sent from the app to the sidecar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ControlClientMessage {
    /// First frame; authenticates with the sidecar token.
    Hello {
        /// Protocol version the client speaks.
        protocol_version: u32,
        /// Sidecar token (`connect.token`).
        token: String,
        /// Client identifier string.
        client: String,
    },
    /// Correlated request after a successful hello.
    Request {
        /// Client-chosen id unique per connection.
        id: RequestId,
        /// Request to run.
        request: ControlRequest,
    },
}

/// What a daemon calls itself when it cannot learn its host name; no name worth showing.
pub const UNNAMED_DAEMON_NAME: &str = "kas daemon";

/// Device management requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ControlRequest {
    /// Lists stored devices. Returns [`ControlOutput::Devices`].
    ListDevices,
    /// Pairs with a daemon using a one-time code and stores it. Returns
    /// [`ControlOutput::Device`].
    AddDevice {
        /// Label for the device; empty to take the name the daemon reports.
        name: String,
        /// How to reach it.
        transport: Transport,
        /// One-time pairing code.
        pair_code: SensitiveString,
    },
    /// Changes the label. Returns [`ControlOutput::Device`].
    RenameDevice {
        /// Device id.
        device: String,
        /// New label.
        name: String,
    },
    /// Changes how the device is reached and reconnects. Returns [`ControlOutput::Device`].
    SetTransport {
        /// Device id.
        device: String,
        /// New transport.
        transport: Transport,
    },
    /// Forgets the device, revoking this laptop on the daemon first when asked and reachable.
    /// Returns [`ControlOutput::Removed`].
    RemoveDevice {
        /// Device id.
        device: String,
        /// Revoke this laptop's key on the daemon.
        revoke_remote: bool,
    },
    /// Drops the link and connects again now. Returns [`ControlOutput::Done`].
    ReconnectDevice {
        /// Device id.
        device: String,
    },
    /// Current status of every device. Returns [`ControlOutput::Statuses`].
    DeviceStatusNow,
    /// Forwards a device port to this laptop's loopback. Returns [`ControlOutput::Forward`].
    OpenForward {
        /// Device id.
        device: String,
        /// Port on the device; it must be a server a live agent there has up.
        port: u16,
        /// Wanted local port; the same as `port` when free, else an ephemeral one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        local_port: Option<u16>,
    },
    /// Stops one forward. Returns [`ControlOutput::Forward`] with the closed record.
    CloseForward {
        /// Device id.
        device: String,
        /// Local port of the forward.
        local_port: u16,
    },
    /// Lists open forwards. Returns [`ControlOutput::Forwards`].
    ListForwards {
        /// Only this device's forwards when set.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        device: Option<String>,
    },
}

/// Successful request results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ControlOutput {
    /// Stored devices.
    Devices {
        /// Records in the order they were added.
        devices: Vec<DeviceRecord>,
    },
    /// One device.
    Device {
        /// The record after the change.
        device: DeviceRecord,
    },
    /// Status of every device.
    Statuses {
        /// One entry per device.
        statuses: Vec<DeviceStatusEntry>,
    },
    /// A device was forgotten.
    Removed {
        /// Whether the daemon confirmed that this laptop's key is revoked.
        revoked_remote: bool,
    },
    /// One forward.
    Forward {
        /// The record after the change.
        forward: ForwardRecord,
    },
    /// Open forwards.
    Forwards {
        /// One record per forward.
        forwards: Vec<ForwardRecord>,
    },
    /// Nothing to report.
    Done,
}

/// Status of one device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceStatusEntry {
    /// Device id.
    pub device: String,
    /// Current status.
    pub status: DeviceStatus,
}

/// Result of a request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ControlOutcome {
    /// The request succeeded.
    Success {
        /// Request-specific output.
        output: ControlOutput,
    },
    /// The request failed.
    Failure {
        /// Failure error.
        error: ApiError,
    },
}

/// Pushed sidecar events.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ControlEvent {
    /// A device's status changed.
    DeviceStatusChanged {
        /// Device id.
        device: String,
        /// New status.
        status: DeviceStatus,
    },
    /// A device's forwards changed; list them again.
    ForwardsChanged {
        /// Device id.
        device: String,
    },
}

/// Frame sent from the sidecar to the app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ControlServerMessage {
    /// Hello accepted.
    Welcome {
        /// Protocol version the sidecar speaks.
        protocol_version: u32,
        /// Sidecar package version.
        sidecar_version: String,
    },
    /// Hello refused; the connection closes.
    Rejected {
        /// Why.
        error: ApiError,
    },
    /// Answer to a request.
    Response {
        /// Request id being answered.
        id: RequestId,
        /// Success or failure.
        outcome: ControlOutcome,
    },
    /// Push event.
    Event {
        /// The event.
        event: ControlEvent,
    },
}
