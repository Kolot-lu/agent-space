//! In-memory repository fakes shared by port suites and unit tests.

mod agent;
mod message;
mod permission;
mod project;
mod settings;
mod table;
mod task;

pub use agent::InMemoryAgentRepo;
pub use message::InMemoryMessageRepo;
pub use permission::InMemoryPermissionRepo;
pub use project::InMemoryProjectRepo;
pub use settings::FakeSettingsRepo;
pub use task::InMemoryTaskRepo;
