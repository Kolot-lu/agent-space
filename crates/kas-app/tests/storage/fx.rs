//! Shared fixture for storage service tests.

use kas_app::ports::{CommandRunner, ProgressParsers, ScannedNode, SystemMonitor};
use kas_app::testing::{
    FakeCommandRunner, FakeConnector, FakeProcessScript, FakeProgressParsers, FakeSettingsRepo,
    FakeStorageScanner, FakeSystemMonitor, FakeWorkspace, FixedClock, InMemoryStorageMarks,
    RecordingDeliverer, RecordingEventBus, manual_governor, memory_deps_with_mcp, sample_model,
    write_bare_git_dir,
};
use kas_app::{
    CommandDeps, CommandService, NewProject, ProjectService, ScanSnapshot, StorageDeps,
    StorageService, build_agent_graph,
};
use kas_domain::{
    Agent, AgentKind, AgentName, PermissionMode, Project, ProjectIcon, ProjectName, RoleName,
    StorageItemId,
};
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
    pub(crate) deliverer: Arc<RecordingDeliverer>,
    pub(crate) bus: Arc<RecordingEventBus>,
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
    let deliverer = Arc::new(RecordingDeliverer::new());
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
        deliverer: Arc::clone(&deliverer) as Arc<dyn kas_app::MessageDeliverer>,
    });
    Fx {
        bus: Arc::clone(&bus),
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
        deliverer,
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

    pub(crate) async fn wait_for_scans(&self, count: usize) {
        for _ in 0..50 {
            if self.scanner.scan_count() >= count {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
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

    pub(crate) async fn spawn_agent(
        &self,
        name: &str,
        role: &str,
        kind: AgentKind,
        mode: PermissionMode,
    ) -> kas_app::AppResult<Agent> {
        let (agents, _) = build_agent_graph(self.deps.clone());
        agents.bind_storage(Arc::clone(&self.storage));
        agents
            .spawn(
                self.project.id(),
                AgentName::new(name).unwrap(),
                RoleName::new(role).unwrap(),
                kind,
                sample_model(),
                mode,
            )
            .await
    }

    pub(crate) fn commands_with(
        &self,
        script: FakeProcessScript,
    ) -> (Arc<CommandService>, Arc<FakeCommandRunner>) {
        let runner = Arc::new(FakeCommandRunner::new());
        runner.push_script(script);
        let monitor = Arc::new(FakeSystemMonitor::new());
        monitor.set_admitting_load();
        let settings = Arc::new(FakeSettingsRepo::new());
        let commands = CommandService::new(
            CommandDeps {
                storage: Some(Arc::clone(&self.storage)),
                settings: settings as Arc<dyn kas_app::SettingsRepo>,
                projects: Arc::clone(&self.deps.projects),
                agents: Arc::clone(&self.deps.agents),
                deliverer: Arc::clone(&self.deliverer) as Arc<dyn kas_app::MessageDeliverer>,
                bus: Arc::clone(&self.deps.bus),
                ids: Arc::clone(&self.deps.ids),
                clock: Arc::clone(&self.clock) as Arc<dyn kas_app::Clock>,
                parsers: Arc::new(FakeProgressParsers::new()) as Arc<dyn ProgressParsers>,
                monitor: monitor as Arc<dyn SystemMonitor>,
                runner: Arc::clone(&runner) as Arc<dyn CommandRunner>,
                run_logs: None,
                output_bytes: None,
                journal: None,
                history: None,
            },
            Arc::clone(&self.governor),
        );
        (commands, runner)
    }
}
