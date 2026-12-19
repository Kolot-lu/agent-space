//! In-memory repository fakes shared by port suites and unit tests.

mod agent;
mod attachments;
mod identity_undo;
mod limit_timers;
mod message;
mod permission;
mod project;
mod settings;
mod table;
mod task;

pub use agent::InMemoryAgentRepo;
pub use attachments::InMemoryAttachmentRepo;
pub use identity_undo::InMemoryIdentityUndoRepo;
pub use limit_timers::InMemoryLimitTimerRepo;
pub use message::InMemoryMessageRepo;
pub use permission::InMemoryPermissionRepo;
pub use project::{InMemoryProjectDataLinks, InMemoryProjectRepo};
pub use settings::FakeSettingsRepo;
pub use task::InMemoryTaskRepo;
