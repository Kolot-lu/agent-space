//! Application ports: traits that adapters implement.

mod agent;
mod event_log;
mod repos;
mod system;
mod workspace;

pub use agent::{
    AgentConnector, AgentSession, EventSink, LaunchSpec, McpEndpoint, PermissionPrompt,
    PromptInput, ProviderHealth,
};
pub use event_log::EventLog;
pub use repos::{AgentRepo, MessageRepo, PermissionRepo, ProjectRepo, TaskRepo};
pub use system::{Clock, IdGen};
pub use workspace::Workspace;
