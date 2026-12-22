//! Paired device record and its permission.

use super::key::ClientKey;
use crate::DomainError;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

const MAX_NAME_CHARS: usize = 64;

/// What a paired device may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DevicePermission {
    /// Every command.
    Full,
    /// Read-only commands only.
    ViewOnly,
}

impl DevicePermission {
    /// Stable storage name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::ViewOnly => "view_only",
        }
    }

    /// Parses a storage name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "full" => Some(Self::Full),
            "view_only" => Some(Self::ViewOnly),
            _ => None,
        }
    }
}

/// Stored fields used to rebuild a [`PairedClient`] from persistence.
#[derive(Debug, Clone)]
pub struct RestorePairedClient {
    /// Public key.
    pub key: ClientKey,
    /// Display label.
    pub name: String,
    /// Granted permission.
    pub permission: DevicePermission,
    /// Pairing time.
    pub created_at: OffsetDateTime,
    /// Last accepted handshake.
    pub last_seen: Option<OffsetDateTime>,
    /// Revocation time, when revoked.
    pub revoked_at: Option<OffsetDateTime>,
}

/// A device that completed pairing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairedClient {
    key: ClientKey,
    name: String,
    permission: DevicePermission,
    created_at: OffsetDateTime,
    last_seen: Option<OffsetDateTime>,
    revoked_at: Option<OffsetDateTime>,
}

impl PairedClient {
    /// Creates a freshly paired client.
    ///
    /// # Errors
    /// [`DomainError::Invalid`] when the trimmed name is not 1..=64 characters.
    pub fn new(
        key: ClientKey,
        name: &str,
        permission: DevicePermission,
        now: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        let name = name.trim();
        let count = name.chars().count();
        if count == 0 || count > MAX_NAME_CHARS {
            return Err(DomainError::Invalid {
                field: "client_name",
                reason: "must be 1 to 64 characters",
            });
        }
        Ok(Self {
            key,
            name: name.to_owned(),
            permission,
            created_at: now,
            last_seen: None,
            revoked_at: None,
        })
    }

    /// Rebuilds a stored client without re-validating persisted data.
    #[must_use]
    pub fn restore(parts: RestorePairedClient) -> Self {
        Self {
            key: parts.key,
            name: parts.name,
            permission: parts.permission,
            created_at: parts.created_at,
            last_seen: parts.last_seen,
            revoked_at: parts.revoked_at,
        }
    }

    /// Public key.
    #[must_use]
    pub const fn key(&self) -> ClientKey {
        self.key
    }

    /// Display label.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Granted permission.
    #[must_use]
    pub const fn permission(&self) -> DevicePermission {
        self.permission
    }

    /// Pairing time.
    #[must_use]
    pub const fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    /// Last accepted handshake.
    #[must_use]
    pub const fn last_seen(&self) -> Option<OffsetDateTime> {
        self.last_seen
    }

    /// Revocation time, when revoked.
    #[must_use]
    pub const fn revoked_at(&self) -> Option<OffsetDateTime> {
        self.revoked_at
    }

    /// Whether the client was revoked.
    #[must_use]
    pub const fn is_revoked(&self) -> bool {
        self.revoked_at.is_some()
    }

    /// Returns a copy with another permission.
    #[must_use]
    pub fn with_permission(mut self, permission: DevicePermission) -> Self {
        self.permission = permission;
        self
    }

    /// Returns a copy marked revoked at `at`.
    #[must_use]
    pub fn revoked(mut self, at: OffsetDateTime) -> Self {
        self.revoked_at = Some(at);
        self
    }

    /// Returns a copy with `last_seen` set.
    #[must_use]
    pub fn seen(mut self, at: OffsetDateTime) -> Self {
        self.last_seen = Some(at);
        self
    }
}
