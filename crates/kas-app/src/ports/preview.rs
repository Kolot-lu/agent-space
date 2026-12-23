//! Ports for Preview: OS observation of listening sockets and the agents that may own them.

use crate::AppResult;
use kas_domain::{AgentId, AttachmentId, BindScope};
use std::collections::HashMap;
use std::path::PathBuf;
use time::OffsetDateTime;

/// One TCP socket in the `LISTEN` state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListeningSocket {
    /// Process that owns the socket.
    pub pid: u32,
    /// Local port.
    pub port: u16,
    /// Which interfaces accept connections.
    pub bind: BindScope,
}

/// Lists the TCP sockets in the `LISTEN` state (blocking; call from a blocking thread).
pub trait ListeningPorts: Send + Sync {
    /// Every listening TCP socket the daemon's user may see.
    ///
    /// # Errors
    /// [`crate::AppError::Runtime`] when the OS refuses the listing.
    fn listening(&self) -> AppResult<Vec<ListeningSocket>>;
}

/// A process table snapshot: one [`Self::refresh`] per scan, then cheap lookups (blocking).
pub trait ProcessInfo: Send + Sync {
    /// Takes a new snapshot; later queries read it.
    fn refresh(&self);

    /// Parent pid of every known process.
    fn parents(&self) -> HashMap<u32, u32>;

    /// Working directory of `pid`, when known.
    fn cwd(&self, pid: u32) -> Option<PathBuf>;

    /// Arguments of `pid` (argv, never the environment); empty when unknown.
    fn cmdline(&self, pid: u32) -> Vec<String>;
}

/// What identifies one agent's processes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentRoot {
    /// Agent the roots belong to.
    pub agent: AgentId,
    /// Pids whose descendants belong to the agent (its session process, its running commands).
    pub pids: Vec<u32>,
    /// Directories whose processes belong to the agent (its worktrees or project folder).
    pub dirs: Vec<PathBuf>,
}

/// Source of the agents to match listeners against.
#[async_trait::async_trait]
pub trait AgentRoots: Send + Sync {
    /// Every agent with its session pid and directories (command pids are added by the service).
    ///
    /// # Errors
    /// Storage failures.
    async fn roots(&self) -> AppResult<Vec<AgentRoot>>;
}

/// Links a stored screenshot to the agent and server it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenshotLink {
    /// The PNG attachment.
    pub attachment: AttachmentId,
    /// Agent whose server was captured.
    pub agent: AgentId,
    /// Port of that server.
    pub port: u16,
    /// Path requested on the server, starting with `/`.
    pub path: String,
    /// When the shot was taken.
    pub created_at: OffsetDateTime,
}

/// Persistence for Preview screenshots and settings.
#[async_trait::async_trait]
pub trait PreviewRepo: Send + Sync {
    /// Inserts or replaces the link of one attachment.
    ///
    /// # Errors
    /// [`crate::AppError::Storage`] on storage failures.
    async fn save_screenshot(&self, link: &ScreenshotLink) -> AppResult<()>;

    /// Newest `limit` screenshots of `agent`, newest first.
    ///
    /// # Errors
    /// [`crate::AppError::Storage`] on storage failures.
    async fn list_screenshots(&self, agent: AgentId, limit: usize) -> AppResult<Vec<AttachmentId>>;

    /// The browser path set in Preview settings, if any.
    ///
    /// # Errors
    /// [`crate::AppError::Storage`] on storage failures.
    async fn browser_path(&self) -> AppResult<Option<String>>;

    /// Sets or clears the browser path.
    ///
    /// # Errors
    /// [`crate::AppError::Storage`] on storage failures.
    async fn set_browser_path(&self, path: Option<String>) -> AppResult<()>;
}

/// Takes a PNG screenshot of a page with an installed browser.
#[async_trait::async_trait]
pub trait ScreenshotTaker: Send + Sync {
    /// Loads `url` in a headless browser window of `size` (width, height) and returns the PNG,
    /// waiting `wait_ms` of page time before the shot.
    ///
    /// # Errors
    /// [`crate::AppError::Validation`] when no browser is installed; [`crate::AppError::Runtime`]
    /// when the browser fails or times out.
    async fn capture(&self, url: &str, size: (u32, u32), wait_ms: u32) -> AppResult<Vec<u8>>;

    /// The browser binary that would be used: `override_path` when it exists, else the first
    /// installed Chrome, Chromium or Edge.
    fn browser(&self, override_path: Option<&str>) -> Option<PathBuf>;
}
