//! Live `/ui` WebSocket harness for integration tests.

use super::{
    TestCommands, TestStorage, fake_doctor_runner, test_agent_service, test_command_service,
    test_storage_service,
};
use crate::{DaemonIdentity, MemoryService, SetSemanticSearch, ShutdownHandle, UiServer};
use kas_app::ports::EmbedderStatus;
use kas_app::testing::{
    FakeBackupStore, FakeCommandRunner, FakeConnector, FakeModelCatalogRepo, FakeModelDiscovery,
    FakeSettingsRepo, FakeWorkspace, InMemorySecretStore, MemoryFakes, ScriptedProviderSetup,
    memory_deps, utc_limit_service,
};
use kas_app::{
    AgentService, AppError, AppResult, BroadcastEventBus, CommandService, DataService, Deps,
    EventBus, LimitService, MailboxService, ModelCatalogService, ProviderSetupService, SecretStore,
    SettingsRepo,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::net::TcpListener;

/// Live `/ui` test server handles.
pub struct UiHarness {
    /// WebSocket URL (`ws://127.0.0.1:<port>/ui`).
    pub url: String,
    /// Bound TCP address (for port-free checks after shutdown).
    pub addr: std::net::SocketAddr,
    /// Shared application ports (tests may seed busy agents via the agent repo).
    pub deps: Deps,
    /// Connector double shared with the server.
    pub connector: Arc<FakeConnector>,
    /// Process-wide agent service (tests may drive status transitions).
    pub agents: Arc<AgentService>,
    /// Provider limit timers / resume-now.
    pub limits: Arc<LimitService>,
    /// Mailbox service shared with the server.
    pub mailbox: Arc<MailboxService>,
    /// Command queue service shared with the server.
    pub commands: Arc<CommandService>,
    /// Resource governor shared with the server.
    pub governor: Arc<kas_app::ResourceGovernor>,
    /// Storage service shared with the server.
    pub storage: Arc<kas_app::StorageService>,
    /// Planted storage scan snapshot.
    pub storage_scanner: Arc<kas_app::testing::FakeStorageScanner>,
    /// Scripted command runner behind [`Self::commands`].
    pub command_runner: Arc<FakeCommandRunner>,
    /// Model discovery double (for refresh_models tests).
    pub discovery: Arc<FakeModelDiscovery>,
    /// Provider setup probe double.
    pub setup_probe: Arc<ScriptedProviderSetup>,
    /// Settings repo (chosen binaries).
    pub settings_repo: Arc<FakeSettingsRepo>,
    /// Secret store (API keys for Ready).
    pub secrets: Arc<InMemorySecretStore>,
    /// Memory fakes behind the test embedder switch.
    pub memory_fakes: MemoryFakes,
    /// File that stores `{ "semantic_search": bool }` for this harness.
    pub semantic_settings: PathBuf,
    /// Shutdown handle wired into graceful serve.
    pub shutdown: ShutdownHandle,
}

/// Spawns a [`UiServer`] on a random localhost port with the given connector and token.
///
/// # Panics
/// Panics when binding or serving fails.
pub async fn serve_ui(token: &str, connector: Arc<FakeConnector>) -> UiHarness {
    let bus = Arc::new(BroadcastEventBus::new(64));
    let workspace_root = std::env::temp_dir().join(format!(
        "kas-server-ws-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let deps = memory_deps(
        Arc::clone(&bus) as Arc<dyn EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::new(FakeWorkspace::new(workspace_root.clone())),
    );
    let (agents, mailbox, coordinator, settings) = test_agent_service(deps.clone()).await;
    let limits = utc_limit_service(deps.clone(), Arc::clone(&agents), Arc::clone(&mailbox));
    let TestCommands {
        service: commands,
        runner: command_runner,
        monitor: _,
        governor,
    } = test_command_service(&deps, &mailbox);
    let TestStorage {
        service: storage,
        scanner: storage_scanner,
    } = test_storage_service(&deps, Arc::clone(&governor));
    agents.bind_storage(Arc::clone(&storage));
    let overlap = kas_app::OverlapService::new(deps.clone(), Arc::new(kas_app::NoopDeliverer) as _);
    let panic = kas_app::PanicService::new(Arc::clone(&agents), Arc::clone(&commands));
    let checkpoints =
        kas_app::CheckpointService::new(deps.clone(), Arc::clone(&agents), Arc::clone(&mailbox));
    let review = kas_app::ReviewService::new(deps.clone(), Arc::clone(&mailbox))
        .with_checkpoints(Arc::clone(&checkpoints));
    let setup_probe = Arc::new(ScriptedProviderSetup::new());
    let settings_repo = Arc::new(FakeSettingsRepo::new());
    let data = DataService::new(
        Arc::new(FakeBackupStore::new(workspace_root.clone())),
        Arc::clone(&settings_repo) as Arc<dyn SettingsRepo>,
        Arc::clone(&deps.projects),
        Arc::clone(&deps.agents),
        9,
    );
    let secrets = Arc::new(InMemorySecretStore::new());
    let memory_fakes = MemoryFakes::new();
    memory_fakes.embedder.set_status(EmbedderStatus::Disabled);
    let semantic_settings = workspace_root.join("memory").join("settings.json");
    let memory = Arc::new(MemoryService::new(deps.clone(), memory_fakes.deps()));
    let set_semantic_search = test_semantic_switch(
        Arc::clone(&memory_fakes.embedder),
        semantic_settings.clone(),
    );
    let setup = Arc::new(ProviderSetupService::new(
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::clone(&setup_probe) as Arc<dyn kas_app::ProviderSetup>,
        Arc::clone(&secrets) as Arc<dyn SecretStore>,
        Arc::clone(&settings_repo) as Arc<dyn SettingsRepo>,
        Arc::clone(&deps.bus),
        kas_app::ProviderInstallPorts {
            planner: Arc::new(kas_app::testing::FakeInstallPlanner::new())
                as Arc<dyn kas_app::InstallPlanner>,
            fetcher: Arc::new(kas_app::testing::FakeArtifactFetcher::new())
                as Arc<dyn kas_app::ArtifactFetcher>,
            providers_root: workspace_root.join("providers"),
        },
    ));
    let discovery = Arc::new(FakeModelDiscovery::new());
    let model_catalog = Arc::new(ModelCatalogService::new(
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::new(FakeModelCatalogRepo::new()) as Arc<dyn kas_app::ModelCatalogRepo>,
        Arc::clone(&discovery) as Arc<dyn kas_app::ModelDiscovery>,
        Arc::clone(&setup),
        Arc::clone(&deps.clock),
        Arc::clone(&deps.bus),
    ));
    let shutdown = ShutdownHandle::new();
    let app = UiServer::new(
        deps.clone(),
        Arc::clone(&agents),
        Arc::clone(&mailbox),
        coordinator,
        settings,
        crate::UiHost {
            commands: Arc::clone(&commands),
            panic,
            review,
            checkpoints,
            data,
            limits: Arc::clone(&limits),
            setup,
            model_catalog,
            memory,
            governor: Arc::clone(&governor),
            storage: Arc::clone(&storage),
            overlap,
            set_semantic_search,
            doctor: fake_doctor_runner(),
            identity: DaemonIdentity::for_tests(),
            shutdown: shutdown.clone(),
        },
        token.to_owned(),
    )
    .router();
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let shutdown_wait = shutdown.clone();
    tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                shutdown_wait.wait().await;
            })
            .await
            .expect("serve");
    });
    UiHarness {
        url: format!("ws://{addr}/ui"),
        addr,
        deps,
        connector,
        agents,
        limits,
        mailbox,
        commands,
        governor,
        storage,
        storage_scanner,
        command_runner,
        discovery,
        setup_probe,
        settings_repo,
        secrets,
        memory_fakes,
        semantic_settings,
        shutdown,
    }
}

fn test_semantic_switch(
    embedder: Arc<kas_app::testing::FakeEmbedder>,
    settings_path: PathBuf,
) -> SetSemanticSearch {
    Arc::new(move |on| {
        let embedder = Arc::clone(&embedder);
        let settings_path = settings_path.clone();
        Box::pin(async move {
            persist_flag(&settings_path, on)?;
            if on {
                embedder.set_status(EmbedderStatus::Ready);
            } else {
                embedder.set_status(EmbedderStatus::Disabled);
            }
            Ok((
                on,
                kas_app::ports::Embedder::status(embedder.as_ref()).await,
            ))
        })
    })
}

fn persist_flag(path: &Path, enabled: bool) -> AppResult<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|err| AppError::Provider(format!("create memory settings: {err}")))?;
    }
    let temp = path.with_extension("json.tmp");
    let body = serde_json::json!({ "semantic_search": enabled }).to_string();
    std::fs::write(&temp, body.as_bytes())
        .map_err(|err| AppError::Provider(format!("write memory settings: {err}")))?;
    std::fs::rename(&temp, path)
        .map_err(|err| AppError::Provider(format!("replace memory settings: {err}")))?;
    Ok(())
}
