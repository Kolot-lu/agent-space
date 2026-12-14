//! In-memory fakes and generic port suites (feature `testing`).

mod agent;
mod delivery;
mod deps;
mod event_log;
mod folder_scan;
mod mcp_access;
mod model_catalog;
mod provider_auth;
mod provider_install;
mod provider_setup;
mod repos;
mod secrets;
mod stubs;
pub mod suites;
mod system;
mod util;

pub use agent::{FakeConnector, FakeSession, FakeSessionRecord, FakeWorkspace};
pub use delivery::RecordingDeliverer;
pub use deps::{
    mark_bare_git_committed, memory_deps, memory_deps_with_mcp, sample_model, write_bare_git_dir,
};
pub use event_log::InMemoryEventLog;
pub use folder_scan::FakeFolderScanner;
pub use mcp_access::{FakeMcpAccess, IssuedCredential};
pub use model_catalog::{FakeModelCatalogRepo, FakeModelDiscovery};
pub use provider_auth::{FakeProviderAuth, FakeSignInScript, RecordingUrlOpener};
pub use provider_install::{FakeArtifactFetcher, FakeFetchScript, FakeInstallPlanner, sample_plan};
pub use provider_setup::ScriptedProviderSetup;
pub use repos::{
    FakeSettingsRepo, InMemoryAgentRepo, InMemoryMessageRepo, InMemoryPermissionRepo,
    InMemoryProjectRepo, InMemoryTaskRepo,
};
pub use secrets::{InMemorySecretStore, RejectingSecretStore};
pub use stubs::{RejectingConnector, RejectingWorkspace};
pub use system::{FixedClock, RecordingEventBus, SequentialIdGen};
