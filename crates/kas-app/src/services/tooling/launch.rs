//! Launch-time server lists: resolved servers plus skip reasons.

pub(super) use crate::ports::{LaunchMcpServer, LaunchTransport};

/// Servers ready to launch, plus names skipped because a secret was missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchServers {
    /// Enabled servers whose roles match and whose secrets resolved.
    pub servers: Vec<LaunchMcpServer>,
    /// Server names skipped, with a short reason.
    pub skipped: Vec<(String, String)>,
}
