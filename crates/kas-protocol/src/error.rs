//! Wire error payload returned in responses and connect rejection.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Error carried on the wire for failed requests or handshake rejection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ApiError {
    /// Machine-readable error category.
    pub code: ErrorCode,
    /// Human-readable explanation.
    pub message: String,
}

/// Stable error codes understood by the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// Auth token missing or invalid.
    Unauthorized,
    /// Client protocol version is not supported.
    VersionMismatch,
    /// Request payload failed validation.
    BadRequest,
    /// Referenced entity does not exist.
    NotFound,
    /// Entity already exists.
    AlreadyExists,
    /// Domain status transition was rejected.
    InvalidTransition,
    /// Selected provider cannot be used right now.
    ProviderUnavailable,
    /// Daemon refused the request because agents are actively working.
    Busy,
    /// The session lacks permission for this command (view-only device).
    Forbidden,
    /// Too many attempts; retry later.
    RateLimited,
    /// Unexpected daemon failure.
    Internal,
}
