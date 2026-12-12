//! Application services (one per aggregate).

mod agent;
mod mailbox;
mod project;
mod settings;
mod task;

pub use agent::AgentService;
pub use mailbox::{DeliveryPolicy, MailboxService};
pub use project::ProjectService;
pub use settings::{resolve_model, ModelDefaults};
pub use task::TaskService;
