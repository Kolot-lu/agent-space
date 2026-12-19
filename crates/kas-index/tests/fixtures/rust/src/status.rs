/// Readiness of the catalog.
pub enum Status {
    /// Ready to serve lookups.
    Ready,
    /// A write is in progress.
    Busy,
}

/// Default status for a fresh catalog.
pub const DEFAULT_STATUS: Status = Status::Ready;
