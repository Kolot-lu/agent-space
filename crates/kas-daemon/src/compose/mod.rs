//! Build [`Deps`] and the shared service graph, then mount `/ui` and `/mcp` on it.

mod commands;
mod data;
mod finish;
mod iroh;
mod limits;
mod memory;
mod notify;
mod plan;
mod preview;
mod redaction;
mod registry;
mod remote;
mod runtime;
mod services;
mod sessions;
mod settings;
mod startup;
mod templates;
mod transfer;
mod wiring;

use crate::config::Config;
use kas_app::services::{ContextService, MemoryService};
use kas_app::{
    AgentService, ChangesetService, CommandService, Deps, ForgeService, MailboxService,
    ModelCatalogService, OnboardingService, PlanService, ProviderSetupService, QuestionService,
    ResourceGovernor, SecretStore, SettingsService,
};
use kas_mcp::{McpSurface, TokenRegistry};
pub use kas_providers::ProviderClis;
use kas_server::{ShutdownHandle, UiServer};
use runtime::RuntimeGraph;
use std::path::PathBuf;
use std::sync::Arc;
use time::UtcOffset;
use tokio::net::TcpListener;
use wiring::Host;

pub(crate) use commands::load_resource_governor;
pub use data::SchemaTooNewError;
pub(crate) use registry::doctor_connector;

/// Folder under the data dir that provider downloads are installed into.
pub(crate) const PROVIDERS_DIR: &str = "providers";

/// Inputs for wiring the daemon stack (tests pass a temp `data_dir`).
#[derive(Clone)]
pub struct ComposeOptions {
    /// Config (paths, token, provider).
    pub config: Config,
    /// Optional override for the `fake-acp-agent` binary path.
    pub fake_binary: Option<PathBuf>,
    /// Optional override for the fake agent JSON script (`FAKE_ACP_SCRIPT`).
    /// When unset, a default script is written under `data_dir`.
    pub fake_script: Option<PathBuf>,
    /// Optional secret store. Tests inject [`kas_app::testing::InMemorySecretStore`];
    /// production leaves this `None` and uses [`Config::secrets_backend`].
    pub secrets: Option<Arc<dyn SecretStore>>,
    /// Host local UTC offset for provider limit-reset clock phrases (default UTC).
    pub local_offset: UtcOffset,
    /// When true, the fake provider materializes skills into `.claude/skills`.
    pub fake_skills_dir: bool,
    /// Socket and process sources for Preview. Tests inject fakes; production leaves this
    /// `None` and scans the operating system.
    pub preview_ports: Option<kas_app::PreviewPorts>,
    /// Which provider CLIs this daemon may start. Tests pass
    /// [`ProviderClis::Isolated`], so they never reach the ones installed on the machine.
    pub provider_clis: ProviderClis,
}

/// Optional compose inputs used while building the host adapters.
pub(crate) struct HostOpts {
    pub fake_binary: Option<PathBuf>,
    pub fake_script: Option<PathBuf>,
    pub secrets: Option<Arc<dyn SecretStore>>,
    pub local_offset: UtcOffset,
    pub fake_skills_dir: bool,
    pub preview_ports: Option<kas_app::PreviewPorts>,
    pub provider_clis: ProviderClis,
}

/// Wired dependency bundle and services, ready to mount and serve.
pub struct Composed {
    /// Application ports for services and tests.
    pub deps: Deps,
    /// Process-wide agent lifecycle/live-session service, shared by `/ui` and `/mcp`.
    pub agents: Arc<AgentService>,
    /// Process-wide mailbox service, shared by `/ui` and `/mcp`.
    pub mailbox: Arc<MailboxService>,
    /// Process-wide command queue, shared by `/ui` and `/mcp`.
    pub commands: Arc<CommandService>,
    /// Device profile, budget and Auto/Manual limits, shared by later surfaces.
    pub governor: Arc<ResourceGovernor>,
    /// Process-wide model-defaults service, shared by `/ui` and `/mcp`.
    pub settings: Arc<SettingsService>,
    /// Provider install status, chosen binary and API keys.
    pub provider_setup: Arc<ProviderSetupService>,
    /// Live / stored provider model catalogs.
    pub model_catalog: Arc<ModelCatalogService>,
    /// Project memory (index, search, records), shared with `/mcp` in a later step.
    pub memory: Arc<MemoryService>,
    /// Task context packs, shared with `/mcp` in a later step.
    pub context: Arc<ContextService>,
    /// Process-wide plan graph, shared by later `/ui` and `/mcp` layers.
    pub plan: Arc<PlanService>,
    /// Coordinator questions; kept so the asker-stopped listener stays alive.
    pub questions: Arc<QuestionService>,
    /// Process-wide settings changesets, shared by `/mcp` and later `/ui`.
    pub changesets: Arc<ChangesetService>,
    /// Process-wide onboarding service, shared by `/mcp` and later `/ui`.
    pub onboarding: Arc<OnboardingService>,
    /// Bearer-token registry `/mcp` authenticates against; register a spawned agent's token
    /// here before it connects (same registry `McpSurface` resolves against).
    pub mcp_tokens: Arc<TokenRegistry>,
    /// Listener already bound to `config.bind_addr`; its address is the same one baked into
    /// every `McpEndpoint` issued through `deps.mcp` (see [`compose`] for why binding happens
    /// here rather than after this call returns).
    pub listener: TcpListener,
    /// Forge integration (pollers start with the daemon and stop with [`ForgeService::shutdown`]).
    pub forge: Arc<ForgeService>,
    /// Cloneable signal for UI-triggered graceful shutdown; await [`ShutdownHandle::wait`].
    pub shutdown: ShutdownHandle,
    /// Self-update service and the restart flag its installer raises.
    pub update: crate::update::UpdateRuntime,
    /// The iroh endpoint when the daemon runs with `--iroh`; `None` means none was opened.
    pub iroh: Option<kas_remote::IrohAcceptor>,
    /// Spawner of every provider process; `kill_all` before exit or restart.
    pub processes: kas_runtime::ProcessTreeSpawner,
    pub(super) server: UiServer,
    pub(super) mcp: McpSurface,
}

impl Composed {
    /// Consumes the bundle into the merged `/ui` + `/mcp` axum router and its bound listener,
    /// ready for `axum::serve`.
    ///
    /// Serve it with `into_make_service_with_connect_info::<SocketAddr>()`: the device and token
    /// handshakes and the loopback-only `/mcp` need the peer address.
    pub fn into_router_and_listener(self) -> (axum::Router, TcpListener) {
        let mcp = kas_server::require_loopback(self.mcp.into_router());
        let router = self.server.router().merge(mcp);
        (router, self.listener)
    }

    /// The idle exit of an app-started daemon (see [`UiServer::idle_exit_task`]).
    pub fn idle_exit_task(
        &self,
        timing: kas_server::IdleExit,
    ) -> impl std::future::Future<Output = ()> + Send + 'static {
        self.server.idle_exit_task(timing)
    }
}

/// Opens SQLite, binds the listener, builds [`Deps`] with store/runtime/provider adapters,
/// recovers in-flight agent statuses, and builds one shared
/// [`AgentService`]/[`MailboxService`]/[`SettingsService`]/[`kas_app::CoordinatorService`] graph mounted
/// on both the `/ui` WebSocket and the `/mcp` streamable-HTTP surface.
///
/// Installs a real [`kas_providers::AcpConnector`] so spawn can light up. Crash recovery runs once here
/// before either surface is served.
///
/// Binds `config.bind_addr` here, before building `deps.mcp`: every `McpEndpoint` issued
/// afterward needs the real bound port (`config.bind_addr` may ask for port `0`), and this is
/// the only way to know it with no race against a caller binding separately once `compose`
/// returns. The caller gets the listener back on [`Composed`] and must serve it as-is, not bind
/// its own.
///
/// # Errors
/// Returns I/O, SQLite, workspace, provider registry, or crash-recovery failures.
/// Schema-too-new becomes [`SchemaTooNewError`].
///
/// Bind runs before pending-restore and store open so a taken port cannot mutate the live data dir.
pub async fn compose(options: ComposeOptions) -> anyhow::Result<Composed> {
    let ComposeOptions {
        config,
        fake_binary,
        fake_script,
        secrets: secrets_override,
        local_offset,
        fake_skills_dir,
        preview_ports,
        provider_clis,
    } = options;
    let opened = startup::bind_and_open_store(&config).await?;
    let host = wiring::prepare_host(
        &config,
        &opened.store,
        opened.bound_addr,
        HostOpts {
            fake_binary,
            fake_script,
            secrets: secrets_override,
            local_offset,
            fake_skills_dir,
            preview_ports,
            provider_clis,
        },
    )?;
    let governor = commands::build_resource_governor(
        Arc::clone(&host.deps.bus),
        Arc::clone(&host.settings_repo),
    )
    .await?;
    let graph = runtime::wire_runtime(runtime::RuntimeInput {
        deps: &host.deps,
        store: &opened.store,
        settings_repo: Arc::clone(&host.settings_repo),
        governor: Arc::clone(&governor),
        data_dir: &config.data_dir,
        local_offset,
    })
    .await?;
    startup::spawn_checkpoint_prune(Arc::clone(&graph.checkpoints));
    startup::spawn_merge_queue_resume(Arc::clone(&graph.merge_queue));
    startup::recover_agents(&graph.agents).await?;
    finish_compose(
        config,
        local_offset,
        opened.listener,
        host,
        governor,
        graph,
        opened.store,
    )
    .await
}

async fn finish_compose(
    config: Config,
    local_offset: UtcOffset,
    listener: TcpListener,
    host: Host,
    governor: Arc<ResourceGovernor>,
    graph: RuntimeGraph,
    store: kas_store::Store,
) -> anyhow::Result<Composed> {
    let vault = Arc::clone(&host.secrets);
    let remote = remote::build_remote(&config, &store, &host.deps)?;
    let iroh_settings = config.iroh.clone();
    let data_dir = config.data_dir.clone();
    let pairing = Arc::clone(&remote);
    let ready =
        finish::load_after_recovery(&config, local_offset, &host, &governor, &graph, &store)
            .await?;
    let secrets = finish::build_secrets(&store, host.deps.clone(), Arc::clone(&host.secrets));
    let questions = kas_app::QuestionService::new(
        host.deps.clone(),
        Arc::new(store.questions()),
        redaction::feed(&store, &host.deps),
        Arc::clone(&graph.mailbox),
        Arc::clone(&ready.memory_stack.memory),
        Arc::clone(&ready.memory_stack.rules),
    );
    let (changesets, tooling) = settings::build_changesets(
        &store,
        host.deps.clone(),
        Arc::clone(&ready.settings),
        &ready.memory_stack,
        &graph,
        Arc::clone(&secrets),
        config.data_dir.clone(),
    );
    graph.agents.bind_tooling(Arc::clone(&tooling));
    graph
        .agents
        .bind_context(Arc::clone(&ready.memory_stack.context));
    ready
        .memory_stack
        .context
        .bind_tooling(Arc::clone(&tooling));
    ready
        .memory_stack
        .context
        .bind_secrets(Arc::clone(&secrets));
    let onboarding =
        settings::build_onboarding(&store, host.deps.clone(), Arc::clone(&changesets), &graph);
    let forge = finish::build_forge(&store, host.deps.clone(), Arc::clone(&secrets))?;
    let notify = notify::build(&store, &host.deps).await?;
    let services = finish::assemble_services(
        &store,
        graph,
        governor,
        ready,
        host.deps.clone(),
        host.preview_ports.clone(),
        settings::SettingsWire {
            secrets: Arc::clone(&secrets),
            questions,
            changesets,
            onboarding,
            tooling,
            forge,
            notify,
        },
    )?;
    startup::spawn_service_tasks(vault, &services, redaction::feed(&store, &host.deps));
    services.reviewer.bind(
        Arc::clone(&services.agents),
        Arc::clone(&services.review),
        Arc::clone(&services.model_catalog),
        Arc::clone(&services.rules),
        Arc::clone(&services.checkpoints),
    );
    services.reviewer.bind_usage(Arc::clone(&services.usage));
    services
        .reviewer
        .recover_after_crash()
        .await
        .map_err(|err| anyhow::anyhow!("reviewer recovery: {err}"))?;
    services.coordinator.bind_secrets(secrets);
    sessions::start(&services.sessions, &services.agents);
    startup::spawn_lost_command_report(Arc::clone(&services.commands));
    let update = build_update(&config, &store, &host, &services).await?;
    let handshake = services::Handshake {
        identity: services::identity(config.started_by),
        ui_token: config.ui_token,
    };
    let mut composed = services.into_composed(
        host.deps,
        host.mcp_tokens,
        listener,
        handshake,
        remote,
        update,
    );
    composed.iroh = Box::pin(iroh::start(
        iroh_settings.as_ref(),
        &data_dir,
        &store,
        &composed.server,
        pairing,
    ))
    .await?;
    Ok(composed)
}

async fn build_update(
    config: &Config,
    store: &kas_store::Store,
    host: &Host,
    services: &services::AppServices,
) -> anyhow::Result<crate::update::UpdateRuntime> {
    crate::update::build(crate::update::Inputs {
        options: &config.update,
        data_dir: &config.data_dir,
        store,
        clock: Arc::clone(&host.deps.clock),
        agents: Arc::clone(&services.agents),
        data: Arc::clone(&services.data),
    })
    .await
}
