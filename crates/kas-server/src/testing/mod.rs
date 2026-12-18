//! Shared helpers for UI WebSocket integration tests (feature `testing`).

#![allow(
    clippy::doc_markdown,
    clippy::expect_used,
    clippy::missing_panics_doc,
    clippy::panic,
    clippy::too_many_lines,
    clippy::unwrap_used
)]

mod ws;

use crate::DaemonIdentity;
use crate::DoctorRunner;
use crate::ShutdownHandle;
use crate::UiServer;
use kas_app::ports::{CommandRunner, ProgressParsers, SystemMonitor};
use kas_app::testing::{
    FakeBackupStore, FakeCommandRunner, FakeConnector, FakeModelCatalogRepo, FakeModelDiscovery,
    FakeProgressParsers, FakeSettingsRepo, FakeSystemMonitor, FakeWorkspace, InMemorySecretStore,
    ScriptedProviderSetup, memory_deps, utc_limit_service,
};
use kas_app::{
    AgentService, BroadcastEventBus, CommandDeps, CommandLimits, CommandService,
    CoordinatorService, DataService, Deps, DoctorReport, EventBus, LimitService, MailboxService,
    MessageDeliverer, ModelCatalogService, ProviderHealth, ProviderSetupService, SecretStore,
    SettingsRepo, SettingsService, ToolHealth,
};
use kas_domain::{ModelDefaults, ProviderId};
use std::sync::Arc;
use tokio::net::TcpListener;

pub use ws::{
    CreateListResult, WsStream, connect, create_project_and_await_list, create_spawn_and_list_idle,
    expect_agent_response, expect_agents_list_contains, expect_project_response, expect_success,
    expect_welcome, hello_message, recv_server, recv_server_timeout, send_client, send_request,
};

/// Builds the same shared [`AgentService`]/[`MailboxService`]/[`CoordinatorService`] and
/// [`SettingsService`] graph `kas-daemon::compose` wires, for tests that need a bare
/// [`crate::UiServer`] without a full `kas-daemon` compose.
///
/// # Panics
/// Panics when loading the in-memory settings repo fails.
pub async fn test_agent_service(
    deps: Deps,
) -> (
    Arc<AgentService>,
    Arc<MailboxService>,
    Arc<CoordinatorService>,
    Arc<SettingsService>,
) {
    let (agents, mailbox) = kas_app::build_agent_graph(deps.clone());
    let model = kas_app::testing::sample_model();
    let settings = Arc::new(
        SettingsService::load(
            Arc::new(FakeSettingsRepo::new()),
            Arc::clone(&deps.connector),
            Arc::clone(&deps.bus),
            ModelDefaults {
                coordinator: model.clone(),
                worker: model,
            },
        )
        .await
        .expect("load settings"),
    );
    let coordinator = Arc::new(CoordinatorService::new(
        deps,
        Arc::clone(&agents),
        Arc::clone(&mailbox),
        Arc::clone(&settings),
    ));
    (agents, mailbox, coordinator, settings)
}

/// Fake command ports returned by [`test_command_service`].
pub struct TestCommands {
    /// Shared command queue service.
    pub service: Arc<CommandService>,
    /// Scripted process runner (tests push scripts before `run`).
    pub runner: Arc<FakeCommandRunner>,
    /// Controllable load sample.
    pub monitor: Arc<FakeSystemMonitor>,
}

/// Builds a [`CommandService`] on fakes for UI harnesses (same ports as kas-app command tests).
#[must_use]
pub fn test_command_service(deps: &Deps, mailbox: &Arc<MailboxService>) -> TestCommands {
    let monitor = Arc::new(FakeSystemMonitor::new());
    monitor.set_admitting_load();
    let runner = Arc::new(FakeCommandRunner::new());
    let deliverer: Arc<dyn MessageDeliverer> =
        kas_app::MailboxNotifier::new(Arc::clone(mailbox), Arc::clone(&deps.agents));
    let service = CommandService::new(
        fake_command_deps(deps, deliverer, Arc::clone(&runner), Arc::clone(&monitor)),
        CommandLimits::default(),
    );
    TestCommands {
        service,
        runner,
        monitor,
    }
}

fn fake_command_deps(
    deps: &Deps,
    deliverer: Arc<dyn MessageDeliverer>,
    runner: Arc<FakeCommandRunner>,
    monitor: Arc<FakeSystemMonitor>,
) -> CommandDeps {
    let parsers = Arc::new(FakeProgressParsers::new()) as Arc<dyn ProgressParsers>;
    CommandDeps {
        clock: Arc::clone(&deps.clock),
        ids: Arc::clone(&deps.ids),
        bus: Arc::clone(&deps.bus),
        agents: Arc::clone(&deps.agents),
        projects: Arc::clone(&deps.projects),
        deliverer,
        runner: runner as Arc<dyn CommandRunner>,
        monitor: monitor as Arc<dyn SystemMonitor>,
        parsers,
        settings: Arc::new(FakeSettingsRepo::new()) as Arc<dyn SettingsRepo>,
    }
}

/// Static doctor runner that reports the fake provider as healthy (WS tests).
#[must_use]
pub fn fake_doctor_runner() -> DoctorRunner {
    Arc::new(|| {
        Box::pin(async {
            DoctorReport {
                providers: vec![ProviderHealth {
                    provider: ProviderId::new("fake").expect("provider"),
                    installed: true,
                    version: Some("fake".into()),
                    logged_in: Some(true),
                    problems: Vec::new(),
                    fix_hint: None,
                }],
                tools: vec![ToolHealth {
                    name: "git".into(),
                    installed: true,
                    version: Some("test".into()),
                    fix_hint: None,
                }],
            }
        })
    })
}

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
    } = test_command_service(&deps, &mailbox);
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
        command_runner,
        discovery,
        setup_probe,
        settings_repo,
        secrets,
        shutdown,
    }
}

/// Connects, sends hello, and waits for welcome.
pub async fn connect_welcomed(url: &str, token: &str, client: &str) -> ws::WsStream {
    let mut stream = connect(url).await;
    send_client(&mut stream, &hello_message(token, client)).await;
    expect_welcome(&mut stream).await;
    stream
}
