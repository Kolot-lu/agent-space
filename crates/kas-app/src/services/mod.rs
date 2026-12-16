//! Application services (one per aggregate).

mod agent;
mod commands;
mod coordinator;
mod mailbox;
mod model_catalog;
mod project;
mod provider_setup;
mod settings;
mod task;

pub use agent::{AgentService, build_agent_graph};
pub use commands::{
    CommandDeps, CommandFilter, CommandLimits, CommandService, RunCommandRequest, admit,
    result_prompt,
};
pub use coordinator::CoordinatorService;
pub use mailbox::{DeliveryPolicy, MailboxService};
pub use model_catalog::{CATALOG_STALE_AFTER, ModelCatalogService, ModelCatalogView};
pub use project::{EditOrigin, NewProject, ProjectService};
pub use provider_setup::{ProviderAuthPorts, ProviderInstallPorts, ProviderSetupService};
pub use settings::{SettingsService, resolve_model};
pub use task::TaskService;
