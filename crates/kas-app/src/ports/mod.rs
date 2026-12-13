//! Application ports: traits that adapters implement.

mod agent;
mod delivery;
mod doctor;
mod event_log;
mod mcp_access;
mod repos;
mod settings_repo;
mod system;
mod workspace;

pub use agent::{
    AgentConnector, AgentSession, EventSink, LaunchSpec, McpEndpoint, ModelOption,
    PermissionPrompt, PromptInput, ProviderAvailability, ProviderHealth, ProviderInfo,
};
pub use delivery::{MessageDeliverer, NoopDeliverer};
pub use doctor::{DoctorReport, ToolHealth};
pub use event_log::EventLog;
pub use mcp_access::{McpAccess, McpToolset};
pub use repos::{AgentRepo, MessageRepo, PermissionRepo, ProjectRepo, TaskRepo};
pub use settings_repo::{SettingsRepo, StoredSettings};
pub use system::{Clock, IdGen};
pub use workspace::Workspace;
