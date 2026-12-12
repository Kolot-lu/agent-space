//! In-memory fakes and generic port suites (feature `testing`).

mod event_log;
mod repos;
pub mod suites;
mod system;
mod util;

pub use event_log::InMemoryEventLog;
pub use repos::{
    InMemoryAgentRepo, InMemoryMessageRepo, InMemoryPermissionRepo, InMemoryProjectRepo,
    InMemoryTaskRepo,
};
pub use system::{FixedClock, RecordingEventBus, SequentialIdGen};
