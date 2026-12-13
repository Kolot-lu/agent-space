//! Process configuration loaded once at startup.

use std::net::SocketAddr;
use std::path::PathBuf;

/// Default UI bind address (`127.0.0.1:7420`).
#[must_use]
pub fn default_bind_addr() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], 7420))
}

/// Platform data directory for Agent Space (`directories` project dirs).
///
/// # Errors
/// Returns an error when the OS data directory cannot be resolved.
pub fn default_data_dir() -> anyhow::Result<PathBuf> {
    let dirs = directories::ProjectDirs::from("", "agent-space", "agent-space")
        .ok_or_else(|| anyhow::anyhow!("could not resolve project data directory"))?;
    Ok(dirs.data_dir().to_path_buf())
}

/// Daemon configuration: paths, bind address, auth token and default provider.
#[derive(Debug, Clone)]
pub struct Config {
    /// Root directory for the SQLite database and worktrees.
    pub data_dir: PathBuf,
    /// Bearer token expected from UI WebSocket clients.
    pub ui_token: String,
    /// Address the UI WebSocket server binds to.
    pub bind_addr: SocketAddr,
    /// Default provider id for new sessions (`fake` unless configured).
    pub provider_default: String,
}

impl Config {
    /// Builds a config from already-resolved values.
    #[must_use]
    pub fn new(
        data_dir: PathBuf,
        ui_token: String,
        bind_addr: SocketAddr,
        provider_default: String,
    ) -> Self {
        Self {
            data_dir,
            ui_token,
            bind_addr,
            provider_default,
        }
    }

    /// Path of the SQLite database under [`Self::data_dir`].
    #[must_use]
    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("agent-space.db")
    }

    /// Base directory for agent git worktrees.
    #[must_use]
    pub fn worktrees_dir(&self) -> PathBuf {
        self.data_dir.join("worktrees")
    }
}
