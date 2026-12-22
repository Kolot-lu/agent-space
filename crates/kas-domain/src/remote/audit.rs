//! Audit trail of mutating commands from remote devices.

use super::key::ClientKey;
use time::OffsetDateTime;

/// Result of an audited command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditOutcome {
    /// The command succeeded.
    Ok,
    /// The command failed.
    Error,
}

impl AuditOutcome {
    /// Stable storage name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Error => "error",
        }
    }

    /// Parses a storage name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "ok" => Some(Self::Ok),
            "error" => Some(Self::Error),
            _ => None,
        }
    }
}

/// One audited remote command. Holds the variant name only, never arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteAuditEntry {
    /// Device that issued the command.
    pub client_key: ClientKey,
    /// Device label at the time.
    pub client_name: String,
    /// Command variant name.
    pub command: String,
    /// When the command finished.
    pub at: OffsetDateTime,
    /// Result.
    pub outcome: AuditOutcome,
}
