//! Who the running daemon is: version, build and how it was started.

/// Who started the daemon process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartedBy {
    /// The desktop app started it (`kas serve --started-by app`); the app may stop it.
    App,
    /// A service unit supervises it; the app never stops it.
    Service,
    /// Started by hand.
    Manual,
}

/// Identity strings shown in the UI handshake and diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaemonIdentity {
    /// Package version (`CARGO_PKG_VERSION`).
    pub version: String,
    /// Full process identity (`<git>+<mtime>:<size>`), compared by the UI to detect stale daemons.
    pub build_id: String,
    /// Who started this process.
    pub started_by: StartedBy,
    /// When this process started, milliseconds since the Unix epoch.
    pub started_at_ms: i64,
}

impl DaemonIdentity {
    /// Builds identity strings for tests and local harnesses.
    #[must_use]
    pub fn for_tests() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            build_id: "test-build".to_owned(),
            started_by: StartedBy::Manual,
            started_at_ms: 0,
        }
    }
}
