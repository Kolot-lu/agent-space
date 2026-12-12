//! In-memory fakes and generic port suites (feature `testing`).

mod agent;
mod delivery;
mod deps;
mod event_log;
mod repos;
mod stubs;
pub mod suites;
mod system;
mod util;

pub use agent::{FakeConnector, FakeSession, FakeSessionRecord, FakeWorkspace};
pub use delivery::RecordingDeliverer;
pub use deps::{memory_deps, sample_model, write_bare_git_dir};
pub use event_log::InMemoryEventLog;
pub use repos::{
    InMemoryAgentRepo, InMemoryMessageRepo, InMemoryPermissionRepo, InMemoryProjectRepo,
    InMemoryTaskRepo,
};
pub use stubs::{RejectingConnector, RejectingWorkspace};
pub use system::{FixedClock, RecordingEventBus, SequentialIdGen};
