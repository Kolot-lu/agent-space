//! Shared fixture for storage service tests.

use kas_app::ports::ScannedNode;
use kas_app::testing::{
    FakeConnector, FakeSettingsRepo, FakeStorageScanner, FakeWorkspace, FixedClock,
    InMemoryStorageMarks, RecordingEventBus, manual_governor, memory_deps_with_mcp,
    write_bare_git_dir,
};
use kas_app::{NewProject, ProjectService, ScanSnapshot, StorageDeps, StorageService};
use kas_domain::{Project, ProjectIcon, ProjectName, StorageItemId};
use std::sync::Arc;
use time::OffsetDateTime;

pub(crate) struct Fx {
    pub(crate) _root: tempfile::TempDir,
    pub(crate) deps: kas_app::Deps,
    pub(crate) connector: Arc<FakeConnector>,
    pub(crate) workspace: Arc<FakeWorkspace>,
    pub(crate) scanner: Arc<FakeStorageScanner>,
    pub(crate) marks: Arc<InMemoryStorageMarks>,
    pub(crate) clock: Arc<FixedClock>,
    pub(crate) storage: Arc<StorageService>,
    pub(crate) project: Project,
    pub(crate) governor: Arc<kas_app::ResourceGovernor>,
}

pub(crate) async fn fx() -> Fx {
    let root = tempfile::tempdir().expect("root");
    write_bare_git_dir(root.path(), "main");
    let connector = Arc::new(FakeConnector::new());
    let workspace = Arc::new(FakeWorkspace::new(root.path().join("legacy")));
    let bus = Arc::new(RecordingEventBus::new());
    let mcp = Arc::new(kas_app::testing::FakeMcpAccess::new());
    let deps = memory_deps_with_mcp(
        bus.clone() as Arc<dyn kas_app::EventBus>,
        connector.clone() as Arc<dyn kas_app::AgentConnector>,
        workspace.clone() as Arc<dyn kas_app::Workspace>,
        mcp as Arc<dyn kas_app::McpAccess>,
    );
    let project = ProjectService::new(deps.clone())
        .create(NewProject {
            name: ProjectName::new("Store").unwrap(),
            root: root.path().to_path_buf(),
            description: None,
            icon: ProjectIcon::Monogram,
        })
        .await
        .unwrap();
    let clock = Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH));
    let marks = Arc::new(InMemoryStorageMarks::new());
    let scanner = Arc::new(FakeStorageScanner::new());
    let settings = Arc::new(FakeSettingsRepo::new());
    let governor = manual_governor(
        Arc::clone(&settings) as Arc<dyn kas_app::SettingsRepo>,
        kas_app::CommandLimits::default(),
    );
    let storage = StorageService::new(StorageDeps {
        data_dir: root.path().join("data"),
        governor: Arc::clone(&governor),
        bus: Arc::clone(&deps.bus),
        clock: Arc::clone(&clock) as Arc<dyn kas_app::Clock>,
        marks: Arc::clone(&marks) as Arc<dyn kas_app::StorageMarks>,
        scanner: Arc::clone(&scanner) as Arc<dyn kas_app::StorageScanner>,
        workspace: Arc::clone(&workspace) as Arc<dyn kas_app::Workspace>,
        agents: Arc::clone(&deps.agents),
        projects: Arc::clone(&deps.projects),
    });
    Fx {
        _root: root,
        deps,
        connector,
        workspace,
        scanner,
        marks,
        clock,
        storage,
        project,
        governor,
    }
}

impl Fx {
    pub(crate) fn plant(&self, items: Vec<ScannedNode>) {
        self.scanner.set_snapshot(ScanSnapshot {
            items,
            volume_free_bytes: 0,
            volume_total_bytes: 0,
        });
    }

    pub(crate) async fn scan(&self) {
        self.storage.scan_now(self.project.id()).await.unwrap();
    }

    pub(crate) async fn item_id(&self, rel_path: &str) -> StorageItemId {
        self.storage
            .report(self.project.id())
            .await
            .unwrap()
            .items
            .iter()
            .find(|item| item.rel_path == rel_path)
            .unwrap()
            .id
    }
}
