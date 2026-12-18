//! Build [`Deps`] and the shared service graph, then mount `/ui` and `/mcp` on it.

mod commands;
mod data;
mod limits;

use crate::config::Config;
use crate::doctor::collect_report_with_setup;
use crate::fake_binary::{fake_binary_available, resolve_fake_binary};
use crate::model_catalog_jobs::wire_model_catalog;
use crate::system::{UuidV7IdGen, WallClock, shared_bus};
use commands::build_command_service;
use kas_app::{
    AgentService, CheckpointService, CommandService, CoordinatorService, DataService, Deps,
    LimitService, MailboxService, ModelCatalogService, PanicService, ProviderAuthPorts,
    ProviderInstallPorts, ProviderSetupService, ReviewService, SecretStore, SettingsRepo,
    SettingsService, build_agent_graph,
};
use kas_domain::{ModelChoice, ModelDefaults, ProviderId};
use kas_mcp::{McpApp, McpSurface, TokenMcpAccess, TokenRegistry};
use kas_providers::{
    AcpConnector, CliProviderAuth, ProfileProviderSetup, ProviderInstallPlanner,
    ProviderLaunchPrep, ProviderRegistry, SearchRoots,
};
use kas_runtime::{
    FsProjectAssets, GitFolderScanner, GitWorkspace, HttpArtifactFetcher, KeyringSecretStore,
    SystemUrlOpener,
};
use kas_server::{DaemonIdentity, DoctorRunner, ShutdownHandle, UiHost, UiServer};
use kas_store::Store;
use rmcp::transport::StreamableHttpServerConfig;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::UtcOffset;
use tokio::net::TcpListener;

pub use data::SchemaTooNewError;

/// Minimal script so `fake-acp-agent` can complete `session/new` without `FAKE_ACP_SCRIPT`.
const DEFAULT_FAKE_SCRIPT: &str = "{\n  \"session_id\": \"fake-default\",\n  \"turns\": []\n}\n";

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
    /// production leaves this `None` and uses the OS keychain.
    pub secrets: Option<Arc<dyn SecretStore>>,
    /// Host local UTC offset for provider limit-reset clock phrases (default UTC).
    pub local_offset: UtcOffset,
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
    /// Process-wide model-defaults service, shared by `/ui` and `/mcp`.
    pub settings: Arc<SettingsService>,
    /// Provider install status, chosen binary and API keys.
    pub provider_setup: Arc<ProviderSetupService>,
    /// Live / stored provider model catalogs.
    pub model_catalog: Arc<ModelCatalogService>,
    /// Bearer-token registry `/mcp` authenticates against; register a spawned agent's token
    /// here before it connects (same registry `McpSurface` resolves against).
    pub mcp_tokens: Arc<TokenRegistry>,
    /// Listener already bound to `config.bind_addr`; its address is the same one baked into
    /// every `McpEndpoint` issued through `deps.mcp` (see [`compose`] for why binding happens
    /// here rather than after this call returns).
    pub listener: TcpListener,
    /// Cloneable signal for UI-triggered graceful shutdown; await [`ShutdownHandle::wait`].
    pub shutdown: ShutdownHandle,
    server: UiServer,
    mcp: McpSurface,
}

impl Composed {
    /// Consumes the bundle into the merged `/ui` + `/mcp` axum router and its bound listener,
    /// ready for `axum::serve`.
    pub fn into_router_and_listener(self) -> (axum::Router, TcpListener) {
        let router = self.server.router().merge(self.mcp.into_router());
        (router, self.listener)
    }
}

/// Opens SQLite, binds the listener, builds [`Deps`] with store/runtime/provider adapters,
/// recovers in-flight agent statuses, and builds one shared
/// [`AgentService`]/[`MailboxService`]/[`SettingsService`]/[`CoordinatorService`] graph mounted
/// on both the `/ui` WebSocket and the `/mcp` streamable-HTTP surface.
///
/// Installs a real [`AcpConnector`] so spawn can light up. Crash recovery runs once here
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
#[allow(clippy::too_many_lines)]
pub async fn compose(options: ComposeOptions) -> anyhow::Result<Composed> {
    let ComposeOptions {
        config,
        fake_binary,
        fake_script,
        secrets: secrets_override,
        local_offset,
    } = options;
    std::fs::create_dir_all(&config.data_dir).map_err(|source| {
        anyhow::anyhow!("create data dir {}: {source}", config.data_dir.display())
    })?;
    // Bind first: a failure here must leave the data dir untouched (no restore, no open).
    let listener = TcpListener::bind(config.bind_addr)
        .await
        .map_err(|err| anyhow::anyhow!("bind {}: {err}", config.bind_addr))?;
    let bound_addr = listener
        .local_addr()
        .map_err(|err| anyhow::anyhow!("resolve bound address: {err}"))?;
    data::apply_staged_restore(&config.data_dir)?;
    let store = data::open_store(&config.db_path())?;
    let settings_repo: Arc<dyn SettingsRepo> = Arc::new(store.settings());
    let secrets: Arc<dyn SecretStore> =
        secrets_override.unwrap_or_else(|| Arc::new(KeyringSecretStore::new("agent-space")));
    let roots = SearchRoots::host();
    let workspace = GitWorkspace::new(config.worktrees_dir())
        .map_err(|err| anyhow::anyhow!("git workspace: {err}"))?;
    let fake_bin = fake_binary.unwrap_or_else(resolve_fake_binary);
    let script = resolve_fake_script(&config.data_dir, fake_script)?;
    let registry = build_registry(fake_bin, Some(script), local_offset)?;
    let fallback = default_model_defaults(&registry, &config.provider_default)?;
    let connector = Arc::new(AcpConnector::new(registry).with_settings(Arc::clone(&settings_repo)));
    let mcp_tokens = Arc::new(TokenRegistry::new());
    let mcp = Arc::new(TokenMcpAccess::new(
        Arc::clone(&mcp_tokens),
        format!("http://{bound_addr}/mcp"),
    ));
    let project_assets = FsProjectAssets::new(&config.data_dir)
        .map_err(|err| anyhow::anyhow!("project assets: {err}"))?;
    let deps = app_deps(
        &store,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        mcp,
        workspace,
        project_assets,
        Arc::clone(&settings_repo),
        Arc::clone(&secrets),
        roots.clone(),
    );
    let (agents, mailbox) = build_agent_graph(deps.clone());
    let commands = build_command_service(&deps, &mailbox, Arc::clone(&settings_repo)).await?;
    let panic = PanicService::new(Arc::clone(&agents), Arc::clone(&commands));
    let checkpoints =
        CheckpointService::new(deps.clone(), Arc::clone(&agents), Arc::clone(&mailbox));
    let review = ReviewService::new(deps.clone(), Arc::clone(&mailbox))
        .with_checkpoints(Arc::clone(&checkpoints));
    let data = data::wire_data_service(
        &store,
        Arc::clone(&settings_repo),
        Arc::clone(&deps.projects),
        Arc::clone(&deps.agents),
    )?;
    let prune_on_start = Arc::clone(&checkpoints);
    tokio::spawn(async move {
        if let Err(err) = prune_on_start.prune().await {
            tracing::warn!(%err, "checkpoint prune on daemon start failed");
        }
    });
    let recovered = agents
        .recover_after_crash()
        .await
        .map_err(|err| anyhow::anyhow!("crash recovery: {err}"))?;
    tracing::info!(
        count = recovered.len(),
        "crash recovery: transitioned in-flight agents to Stopped"
    );
    let settings = load_settings(
        &store,
        Arc::clone(&deps.connector),
        Arc::clone(&deps.bus),
        fallback,
    )
    .await?;
    let provider_setup = build_provider_setup(
        &deps,
        Arc::clone(&settings_repo),
        secrets,
        roots,
        config.data_dir.join("providers"),
    )?;
    let model_catalog = wire_model_catalog(&deps, &store, connector.as_ref(), &provider_setup);
    let limits = limits::wire_limit_service(
        &deps,
        Arc::clone(&agents),
        Arc::clone(&mailbox),
        local_offset,
    );
    let services = AppServices {
        agents: Arc::clone(&agents),
        mailbox: Arc::clone(&mailbox),
        commands: Arc::clone(&commands),
        panic,
        review,
        checkpoints,
        data,
        limits,
        settings: Arc::clone(&settings),
        provider_setup,
        model_catalog,
        coordinator: Arc::new(CoordinatorService::new(
            deps.clone(),
            agents,
            mailbox,
            settings,
        )),
        local_offset,
    };
    Ok(services.into_composed(deps, mcp_tokens, listener, config.ui_token))
}

/// Process-wide services built before mounting `/ui` and `/mcp`.
struct AppServices {
    agents: Arc<AgentService>,
    mailbox: Arc<MailboxService>,
    commands: Arc<CommandService>,
    panic: Arc<PanicService>,
    review: Arc<ReviewService>,
    checkpoints: Arc<CheckpointService>,
    data: Arc<DataService>,
    limits: Arc<LimitService>,
    settings: Arc<SettingsService>,
    provider_setup: Arc<ProviderSetupService>,
    model_catalog: Arc<ModelCatalogService>,
    coordinator: Arc<CoordinatorService>,
    local_offset: UtcOffset,
}

impl AppServices {
    fn into_composed(
        self,
        deps: Deps,
        mcp_tokens: Arc<TokenRegistry>,
        listener: TcpListener,
        ui_token: String,
    ) -> Composed {
        let mcp = build_mcp_surface(Arc::clone(&mcp_tokens), &deps, &self);
        let shutdown = ShutdownHandle::new();
        let doctor_connector = Arc::clone(&deps.connector);
        let doctor_setup = Arc::clone(&self.provider_setup);
        let doctor: DoctorRunner = Arc::new(move || {
            let connector = Arc::clone(&doctor_connector);
            let setup = Arc::clone(&doctor_setup);
            Box::pin(async move {
                collect_report_with_setup(connector.as_ref(), Some(setup.as_ref())).await
            })
        });
        let server = UiServer::new(
            deps.clone(),
            Arc::clone(&self.agents),
            Arc::clone(&self.mailbox),
            Arc::clone(&self.coordinator),
            Arc::clone(&self.settings),
            UiHost {
                commands: Arc::clone(&self.commands),
                panic: Arc::clone(&self.panic),
                review: Arc::clone(&self.review),
                checkpoints: Arc::clone(&self.checkpoints),
                data: Arc::clone(&self.data),
                limits: Arc::clone(&self.limits),
                setup: Arc::clone(&self.provider_setup),
                model_catalog: Arc::clone(&self.model_catalog),
                doctor,
                identity: DaemonIdentity {
                    version: env!("CARGO_PKG_VERSION").to_owned(),
                    build_id: crate::process_identity(),
                },
                shutdown: shutdown.clone(),
            },
            ui_token,
        );
        Composed {
            deps,
            agents: self.agents,
            mailbox: self.mailbox,
            commands: self.commands,
            settings: self.settings,
            provider_setup: self.provider_setup,
            model_catalog: self.model_catalog,
            mcp_tokens,
            listener,
            shutdown,
            server,
            mcp,
        }
    }
}

fn build_mcp_surface(
    mcp_tokens: Arc<TokenRegistry>,
    deps: &Deps,
    services: &AppServices,
) -> McpSurface {
    let mcp_app = McpApp::new(
        deps.clone(),
        Arc::clone(&services.agents),
        Arc::clone(&services.mailbox),
        Arc::clone(&services.commands),
        Arc::clone(&services.settings),
        Arc::clone(&services.model_catalog),
        Arc::clone(&services.review),
        Arc::clone(&services.checkpoints),
        Arc::clone(&services.limits),
        services.local_offset,
    );
    // Legacy session mode (the rmcp default) so `initialize` issues `Mcp-Session-Id`:
    // Claude Code's streamable-HTTP client reports "failed to connect" without it.
    // No SSE keep-alive pings, so finite POST bodies complete.
    let mcp_config = StreamableHttpServerConfig::default().with_sse_keep_alive(None);
    McpSurface::new(mcp_tokens, mcp_app).with_config(mcp_config)
}

fn build_provider_setup(
    deps: &Deps,
    settings_repo: Arc<dyn SettingsRepo>,
    secrets: Arc<dyn SecretStore>,
    roots: SearchRoots,
    providers_root: std::path::PathBuf,
) -> anyhow::Result<Arc<ProviderSetupService>> {
    let fetcher = Arc::new(
        HttpArtifactFetcher::new().map_err(|err| anyhow::anyhow!("artifact fetcher: {err}"))?,
    );
    let planner = Arc::new(ProviderInstallPlanner::new(
        Arc::clone(&fetcher) as Arc<dyn kas_app::ArtifactFetcher>
    ));
    Ok(Arc::new(
        ProviderSetupService::new(
            Arc::clone(&deps.connector),
            Arc::new(ProfileProviderSetup::new(settings_repo.clone(), roots)),
            secrets,
            settings_repo,
            Arc::clone(&deps.bus),
            ProviderInstallPorts {
                planner,
                fetcher,
                providers_root,
            },
        )
        .with_auth(ProviderAuthPorts::new(
            Arc::new(CliProviderAuth::new()),
            Arc::new(SystemUrlOpener::new()),
        )),
    ))
}

#[allow(clippy::too_many_arguments)]
fn app_deps(
    store: &Store,
    connector: Arc<dyn kas_app::AgentConnector>,
    mcp: Arc<TokenMcpAccess>,
    workspace: GitWorkspace,
    project_assets: FsProjectAssets,
    settings: Arc<dyn SettingsRepo>,
    secrets: Arc<dyn SecretStore>,
    roots: SearchRoots,
) -> Deps {
    Deps {
        projects: Arc::new(store.projects()),
        agents: Arc::new(store.agents()),
        tasks: Arc::new(store.tasks()),
        messages: Arc::new(store.messages()),
        permissions: Arc::new(store.permissions()),
        identity_undo: Arc::new(store.identity_undo()),
        limit_timers: Arc::new(store.limit_timers()),
        project_assets: Arc::new(project_assets),
        event_log: Arc::new(store.event_log()),
        connector,
        mcp,
        workspace: Arc::new(workspace),
        folder_scanner: Arc::new(GitFolderScanner::new()),
        bus: shared_bus(),
        clock: Arc::new(WallClock),
        ids: Arc::new(UuidV7IdGen),
        launch: Arc::new(ProviderLaunchPrep::new(settings, secrets, roots)),
    }
}

async fn load_settings(
    store: &Store,
    connector: Arc<dyn kas_app::AgentConnector>,
    bus: Arc<dyn kas_app::EventBus>,
    fallback: ModelDefaults,
) -> anyhow::Result<Arc<SettingsService>> {
    SettingsService::load(Arc::new(store.settings()), connector, bus, fallback)
        .await
        .map(Arc::new)
        .map_err(|err| anyhow::anyhow!("load settings: {err}"))
}

/// Global coordinator/worker defaults from the first catalog model of `provider`.
fn default_model_defaults(
    registry: &ProviderRegistry,
    provider: &str,
) -> anyhow::Result<ModelDefaults> {
    let provider_id = ProviderId::new(provider).map_err(|err| anyhow::anyhow!("{err}"))?;
    let catalog = registry
        .list_models(&provider_id)
        .map_err(|err| anyhow::anyhow!("default model catalog for `{provider}`: {err}"))?;
    let first = catalog.models().first().ok_or_else(|| {
        anyhow::anyhow!("provider `{provider}` has an empty model catalog; cannot pick a default")
    })?;
    let choice = ModelChoice {
        provider: provider_id,
        model: first.id().clone(),
        reasoning_effort: None,
    };
    Ok(ModelDefaults {
        coordinator: choice.clone(),
        worker: choice,
    })
}

fn resolve_fake_script(
    data_dir: &Path,
    override_script: Option<PathBuf>,
) -> anyhow::Result<PathBuf> {
    if let Some(path) = override_script {
        return Ok(path);
    }
    let path = data_dir.join("fake-acp-script.json");
    if !path.exists() {
        std::fs::write(&path, DEFAULT_FAKE_SCRIPT).map_err(|source| {
            anyhow::anyhow!("write default fake script {}: {source}", path.display())
        })?;
    }
    Ok(path)
}

fn build_registry(
    fake_bin: PathBuf,
    fake_script: Option<PathBuf>,
    local_offset: UtcOffset,
) -> anyhow::Result<ProviderRegistry> {
    let mut registry = ProviderRegistry::with_builtins()
        .map_err(|err| anyhow::anyhow!("provider registry: {err}"))?
        .with_local_offset(local_offset);
    if fake_binary_available(&fake_bin) {
        let mut profile = kas_providers::ProviderProfile::fake(fake_bin)
            .map_err(|err| anyhow::anyhow!("fake provider profile: {err}"))?;
        if let Some(script) = fake_script {
            profile = profile.with_script(script);
        }
        registry.insert(profile);
    }
    Ok(registry)
}

/// Builds a connector registry for [`crate::run_doctor`] (same profiles as serve).
pub(crate) fn doctor_connector(
    fake_binary: Option<PathBuf>,
    settings: Option<Arc<dyn SettingsRepo>>,
) -> anyhow::Result<AcpConnector> {
    let fake_bin = fake_binary.unwrap_or_else(resolve_fake_binary);
    let mut connector = AcpConnector::new(build_registry(fake_bin, None, UtcOffset::UTC)?);
    if let Some(settings) = settings {
        connector = connector.with_settings(settings);
    }
    Ok(connector)
}
