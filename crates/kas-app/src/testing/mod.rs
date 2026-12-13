//! In-memory fakes and generic port suites (feature `testing`).

mod agent;
mod delivery;
mod deps;
mod event_log;
mod mcp_access;
mod repos;
mod stubs;
pub mod suites;
mod system;
mod util;

pub use agent::{FakeConnector, FakeSession, FakeSessionRecord, FakeWorkspace};
pub use delivery::RecordingDeliverer;
pub use deps::{memory_deps, memory_deps_with_mcp, sample_model, write_bare_git_dir};
pub use event_log::InMemoryEventLog;
pub use mcp_access::{FakeMcpAccess, IssuedCredential};
pub use repos::{
    FakeSettingsRepo, InMemoryAgentRepo, InMemoryMessageRepo, InMemoryPermissionRepo,
    InMemoryProjectRepo, InMemoryTaskRepo,
};
pub use stubs::{RejectingConnector, RejectingWorkspace};
pub use system::{FixedClock, RecordingEventBus, SequentialIdGen};
