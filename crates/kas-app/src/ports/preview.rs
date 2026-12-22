//! Ports for Preview: OS observation of listening sockets and the agents that may own them.

use crate::AppResult;
use kas_domain::{AgentId, BindScope};
use std::collections::HashMap;
use std::path::PathBuf;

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
