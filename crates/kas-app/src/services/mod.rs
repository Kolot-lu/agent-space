//! Application services (one per aggregate).

mod agent;
mod coordinator;
mod mailbox;
mod project;
mod provider_setup;
mod settings;
mod task;

pub use agent::{AgentService, build_agent_graph};
pub use coordinator::CoordinatorService;
pub use mailbox::{DeliveryPolicy, MailboxService};
pub use project::ProjectService;
pub use provider_setup::{ProviderAuthPorts, ProviderInstallPorts, ProviderSetupService};
pub use settings::{SettingsService, resolve_model};
pub use task::TaskService;
