//! In-memory repository fakes shared by port suites and unit tests.

mod account_usage;
mod agent;
mod attachments;
mod autonomy;
mod changesets;
mod context_snapshots;
mod identity_undo;
mod limit_timers;
mod message;
mod permission;
mod plan;
mod project;
mod reports;
mod rules;
mod secrets;
mod settings;
mod table;
mod task;

pub use account_usage::InMemoryAccountUsageRepo;
pub use agent::InMemoryAgentRepo;
pub use attachments::InMemoryAttachmentRepo;
pub use autonomy::InMemoryAutonomyRepo;
pub use changesets::FakeChangesetRepo;
pub use context_snapshots::FakeContextSnapshotRepo;
pub use identity_undo::InMemoryIdentityUndoRepo;
pub use limit_timers::InMemoryLimitTimerRepo;
pub use message::InMemoryMessageRepo;
pub use permission::InMemoryPermissionRepo;
pub use plan::FakePlanRepo;
pub use project::{InMemoryProjectDataLinks, InMemoryProjectRepo};
pub use reports::{InMemoryFeedRepo, InMemoryReportRepo};
pub use rules::FakeRuleRepo;
pub use secrets::FakeSecretRepo;
pub use settings::FakeSettingsRepo;
pub use task::InMemoryTaskRepo;
