//! Preview: the TCP servers each agent's processes are listening on.

mod forward;
mod roots;
mod scan;
mod screenshots;
mod service;
mod table;
mod types;

pub use roots::AgentRootsFromAgents;
pub use screenshots::{DEFAULT_SIZE, DEFAULT_WAIT_MS, ScreenshotPorts, ScreenshotRequest};
pub use service::{Exclusions, IDLE_INTERVAL, PreviewPorts, PreviewService, WATCHED_INTERVAL};
pub use types::{PreviewServer, ServerState};
