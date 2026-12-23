//! Maintenance session: the frozen wire an app uses to update a daemon whose protocol differs.
//!
//! After a successful login with a different protocol version the daemon answers with the
//! version-mismatch rejection, then sends [`MaintenanceHello`] and keeps the socket open. From
//! then on it accepts only [`MaintenanceRequest`] frames and answers each with
//! [`MaintenanceReply`]; any other frame closes the connection.
//!
//! **These shapes never change.** A later need gets a new message name, so that an app and a
//! daemon of any two versions can still talk here.

use crate::dto::UpdatePhase;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A request of the maintenance session: `{"maintenance":"status"}`,
/// `{"maintenance":"check"}` or `{"maintenance":"apply","version":"1.2.0"}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "maintenance", rename_all = "snake_case")]
pub enum MaintenanceRequest {
    /// Reports the update status.
    Status,
    /// Asks the release feed now, then reports the status.
    Check,
    /// Applies the ready update (`force: false`), then reports the status.
    Apply {
        /// The offered version; must be the one in the status.
        version: String,
    },
}

/// Status inside a [`MaintenanceReply`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MaintenanceStatus {
    /// Version of the running daemon.
    pub daemon_version: String,
    /// Life-cycle phase (`snake_case` names of `UpdatePhase`).
    pub phase: UpdatePhase,
    /// Offered version, when there is one.
    pub available: Option<String>,
    /// Whether this build may install updates.
    pub can_install: bool,
    /// Why not, when `can_install` is false.
    pub reason: Option<String>,
}

/// Answer to every [`MaintenanceRequest`]: `{"maintenance_status":{…}}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MaintenanceReply {
    /// The status after the request.
    pub maintenance_status: MaintenanceStatus,
}

/// Facts about the daemon inside a [`MaintenanceHello`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MaintenanceDaemon {
    /// Protocol version the daemon speaks.
    pub server_protocol: u32,
    /// Daemon package version.
    pub daemon_version: String,
    /// Build identity of the daemon binary.
    pub build_id: String,
}

/// First frame of a maintenance session, right after the version-mismatch rejection:
/// `{"maintenance_hello":{"server_protocol":2,"daemon_version":"1.1.0","build_id":"…"}}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MaintenanceHello {
    /// The daemon the app is talking to.
    pub maintenance_hello: MaintenanceDaemon,
}
