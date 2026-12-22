//! Sidecar control API: device records, transports, status and the `/control` frames.

mod control;
mod device;

pub use control::{
    ControlClientMessage, ControlEvent, ControlOutcome, ControlOutput, ControlRequest,
    ControlServerMessage, DeviceStatusEntry,
};
pub use device::{ConnectPath, DEFAULT_REMOTE_PORT, DeviceRecord, DeviceStatus, Transport};
