//! Sidecar control API: device records, transports, status and the `/control` frames.

mod control;
mod device;
mod forward;

pub use control::{
    ControlClientMessage, ControlEvent, ControlOutcome, ControlOutput, ControlRequest,
    ControlServerMessage, DeviceStatusEntry,
};
pub use device::{ConnectPath, DEFAULT_REMOTE_PORT, DeviceRecord, DeviceStatus, Transport};
pub use forward::{
    FORWARD_HEADER_LIMIT, ForwardHeader, ForwardRecord, ForwardState, ForwardStatus,
};
