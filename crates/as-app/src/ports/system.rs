//! Deterministic time and identifier ports.

use time::OffsetDateTime;
use uuid::Uuid;

/// Source of wall-clock time for use cases and adapters.
pub trait Clock: Send + Sync {
    /// Returns the current instant.
    fn now(&self) -> OffsetDateTime;
}

/// Source of new UUIDs (production: UUID v7).
pub trait IdGen: Send + Sync {
    /// Returns the next identifier.
    fn next_uuid(&self) -> Uuid;
}
