//! Storage service helper for MCP fixtures.

use kas_app::testing::{FakeStorageScanner, InMemoryStorageMarks};
use kas_app::{StorageDeps, StorageMarks, StorageScanner, StorageService};
use std::sync::Arc;

pub(crate) fn mcp_storage_service(
    deps: &kas_app::Deps,
    workspace: Arc<dyn kas_app::Workspace>,
    governor: Arc<kas_app::ResourceGovernor>,
) -> (Arc<StorageService>, Arc<FakeStorageScanner>) {
    let scanner = Arc::new(FakeStorageScanner::new());
    let marks = Arc::new(InMemoryStorageMarks::new());
    let storage = StorageService::new(StorageDeps {
        data_dir: std::env::temp_dir().join("kas-mcp-storage"),
        deliverer: Arc::new(kas_app::NoopDeliverer) as Arc<dyn kas_app::MessageDeliverer>,
        governor,
        bus: Arc::clone(&deps.bus),
        clock: Arc::clone(&deps.clock),
        marks: marks as Arc<dyn StorageMarks>,
        scanner: Arc::clone(&scanner) as Arc<dyn StorageScanner>,
        workspace,
        agents: Arc::clone(&deps.agents),
        projects: Arc::clone(&deps.projects),
    });
    (storage, scanner)
}
