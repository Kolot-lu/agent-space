//! Errors of the sidecar.

use crate::KeyError;
use kas_protocol::{ApiError, DeviceStatus, ErrorCode, UnixMillis};

/// Failure to start or run the sidecar.
#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    /// Filesystem or socket failure.
    #[error("{context}: {source}")]
    Io {
        /// What was being done.
        context: &'static str,
        /// Underlying error.
        source: std::io::Error,
    },
    /// The device file is not valid JSON of the expected shape.
    #[error("devices.json is not readable: {0}")]
    Store(String),
    /// Key handling failed.
    #[error(transparent)]
    Key(#[from] KeyError),
    /// The listen address is not loopback.
    #[error("the sidecar only listens on loopback addresses, not {0}")]
    NotLoopback(std::net::SocketAddr),
}

impl ConnectError {
    pub(crate) const fn io(context: &'static str, source: std::io::Error) -> Self {
        Self::Io { context, source }
    }
}

/// Why a device link or a pairing attempt failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    /// The transport could not be opened.
    #[error("{0}")]
    Transport(String),
    /// The daemon refused this computer (unknown or revoked key, or a bad pairing code).
    #[error("the daemon refused this computer")]
    Unauthorized,
    /// The daemon presented another key than the pinned one.
    #[error("the daemon key differs from the pinned key")]
    WrongDaemon,
    /// The daemon speaks another major protocol version.
    #[error("the daemon speaks an incompatible protocol version")]
    Incompatible {
        /// Daemon version from the error text, when present.
        daemon_version: Option<String>,
    },
    /// The daemon asked us to slow down.
    #[error("too many attempts; try again later")]
    RateLimited,
    /// The daemon sent something unexpected.
    #[error("unexpected reply from the daemon: {0}")]
    Protocol(String),
    /// The connection ended.
    #[error("the connection closed")]
    Closed,
}

impl LinkError {
    /// Whether retrying with the same credentials cannot help.
    #[must_use]
    pub const fn is_terminal(&self) -> bool {
        matches!(self, Self::Unauthorized | Self::WrongDaemon)
    }

    pub(crate) fn status(&self, since: UnixMillis) -> DeviceStatus {
        match self {
            Self::Unauthorized | Self::WrongDaemon => DeviceStatus::Unauthorized,
            Self::Incompatible { daemon_version } => DeviceStatus::Incompatible {
                daemon_version: daemon_version.clone(),
            },
            other => DeviceStatus::Offline {
                since,
                error: other.to_string(),
            },
        }
    }

    pub(crate) fn api(&self) -> ApiError {
        let code = match self {
            Self::Unauthorized | Self::WrongDaemon => ErrorCode::Unauthorized,
            Self::Incompatible { .. } => ErrorCode::VersionMismatch,
            Self::RateLimited => ErrorCode::RateLimited,
            Self::Transport(_) | Self::Protocol(_) | Self::Closed => ErrorCode::ProviderUnavailable,
        };
        ApiError {
            code,
            message: self.to_string(),
        }
    }
}
