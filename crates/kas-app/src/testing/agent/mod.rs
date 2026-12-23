//! In-memory [`AgentConnector`] / [`AgentSession`] / [`Workspace`] doubles for service tests.

mod connector;
mod resume;
mod session;
mod workspace;

pub use connector::FakeConnector;
pub use session::{FakeSession, FakeSessionRecord};
pub use workspace::{FakeWorkspace, PushCall};
