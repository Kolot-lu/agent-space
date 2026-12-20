//! Build [`Deps`] and the shared service graph, then mount `/ui` and `/mcp` on it.

mod commands;
mod data;
mod limits;
mod memory;
mod plan;
mod services;
mod wiring;

use crate::config::Config;
use crate::embed_jobs::spawn_embed_jobs;
use crate::fake_binary::resolve_fake_binary;
use crate::memory_jobs::spawn_memory_jobs;
use crate::model_catalog_jobs::wire_model_catalog;
use crate::overlap_jobs::spawn_overlap_jobs;
use crate::storage_jobs::spawn_storage_jobs;
use crate::summary_jobs::spawn_summary_jobs;
use commands::build_command_service;
use kas_app::services::{ContextService, MemoryService};
use kas_app::{
    AgentService, CheckpointService, CommandService, CoordinatorService, Deps, MailboxNotifier,
    MailboxService, MessageDeliverer, ModelCatalogService, OverlapService, PanicService,
    PlanService, ProviderSetupService, ResourceGovernor, ReviewService, SecretStore, SettingsRepo,
    SettingsService, StorageDeps, StorageMarks, StorageScanner, StorageService, build_agent_graph,
};
use kas_mcp::{McpSurface, TokenMcpAccess, TokenRegistry};
use kas_providers::{AcpConnector, SearchRoots};
use kas_runtime::{
    FsAttachmentFiles, FsProjectAssets, FsStorageScanner, GitWorkspace, KeyringSecretStore,
    SysinfoHostProbe,
};
use kas_server::{ShutdownHandle, UiServer};
use std::path::PathBuf;
use std::sync::Arc;
use time::UtcOffset;
use tokio::net::TcpListener;

pub(crate) use commands::load_resource_governor;
pub use data::SchemaTooNewError;
pub(crate) use wiring::doctor_connector;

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
    /// Bearer-token registry `/mcp` authenticates against; register a spawned agent's token
    /// here before it connects (same registry `McpSurface` resolves against).
    pub mcp_tokens: Arc<TokenRegistry>,
    /// Listener already bound to `config.bind_addr`; its address is the same one baked into
    /// every `McpEndpoint` issued through `deps.mcp` (see [`compose`] for why binding happens
    /// here rather than after this call returns).
    pub listener: TcpListener,
    /// Cloneable signal for UI-triggered graceful shutdown; await [`ShutdownHandle::wait`].
    pub shutdown: ShutdownHandle,
    pub(super) server: UiServer,
    pub(super) mcp: McpSurface,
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
    let script = wiring::resolve_fake_script(&config.data_dir, fake_script)?;
    let registry = wiring::build_registry(fake_bin, Some(script), local_offset)?;
    let fallback = wiring::default_model_defaults(&registry, &config.provider_default)?;
    let connector = Arc::new(AcpConnector::new(registry).with_settings(Arc::clone(&settings_repo)));
    let mcp_tokens = Arc::new(TokenRegistry::new());
    let mcp = Arc::new(TokenMcpAccess::new(
        Arc::clone(&mcp_tokens),
        format!("http://{bound_addr}/mcp"),
    ));
    let project_assets = FsProjectAssets::new(&config.data_dir)
        .map_err(|err| anyhow::anyhow!("project assets: {err}"))?;
    let attachment_files = FsAttachmentFiles::new(&config.data_dir)
        .map_err(|err| anyhow::anyhow!("attachment files: {err}"))?;
    let deps = wiring::app_deps(
        &store,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        mcp,
        workspace,
        project_assets,
        attachment_files,
        Arc::clone(&settings_repo),
        Arc::clone(&secrets),
        roots.clone(),
    );
    let probe = SysinfoHostProbe::new().map_err(|err| anyhow::anyhow!("host probe: {err}"))?;
    let governor = commands::load_resource_governor(
        Arc::clone(&deps.bus),
        Arc::clone(&settings_repo),
        Arc::new(probe) as Arc<dyn kas_app::HostProbe>,
    )
    .await?;
    let (agents, mailbox) = build_agent_graph(deps.clone());
    let deliverer: Arc<dyn MessageDeliverer> =
        MailboxNotifier::new(Arc::clone(&mailbox), Arc::clone(&deps.agents));
    let storage = StorageService::new(StorageDeps {
        projects: Arc::clone(&deps.projects),
        agents: Arc::clone(&deps.agents),
        workspace: Arc::clone(&deps.workspace),
        scanner: Arc::new(FsStorageScanner::new()) as Arc<dyn StorageScanner>,
        marks: Arc::new(store.storage_marks()) as Arc<dyn StorageMarks>,
        clock: Arc::clone(&deps.clock),
        bus: Arc::clone(&deps.bus),
        governor: Arc::clone(&governor),
        data_dir: config.data_dir.clone(),
        deliverer: Arc::clone(&deliverer),
    });
    agents.bind_storage(Arc::clone(&storage));
    let commands = build_command_service(
        &deps,
        Arc::clone(&deliverer),
        Arc::clone(&settings_repo),
        Arc::clone(&storage),
        Arc::clone(&governor),
    )
    .await?;
    let overlap = OverlapService::new(deps.clone(), deliverer);
    spawn_overlap_jobs(Arc::clone(&overlap), deps.clone(), Arc::clone(&governor));
    spawn_storage_jobs(Arc::clone(&storage));
    tracing::info!(
        profile = governor.budget().profile.as_str(),
        heavy_cap = governor.budget().heavy_cap,
        "resource governor ready"
    );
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
    let settings = wiring::load_settings(
        &store,
        Arc::clone(&deps.connector),
        Arc::clone(&deps.bus),
        fallback,
    )
    .await?;
    let provider_setup = wiring::build_provider_setup(
        &deps,
        Arc::clone(&settings_repo),
        secrets,
        roots,
        config.data_dir.join("providers"),
    )?;
    let model_catalog = wire_model_catalog(&deps, &store, connector.as_ref(), &provider_setup);
    let memory_stack = memory::build_memory(
        &deps,
        &store,
        &config.data_dir,
        Arc::clone(&settings),
        Arc::clone(&mailbox),
    )?;
    spawn_memory_jobs(
        Arc::clone(&memory_stack.memory),
        deps.clone(),
        Arc::clone(&governor),
    );
    spawn_embed_jobs(
        Arc::clone(&memory_stack.memory),
        deps.clone(),
        Arc::clone(&memory_stack.embedder),
        Arc::clone(&governor),
    );
    spawn_summary_jobs(Arc::clone(&memory_stack.memory), Arc::clone(&governor));
    let plan = plan::build_plan(&deps, &store);
    let limits = limits::wire_limit_service(
        &deps,
        Arc::clone(&agents),
        Arc::clone(&mailbox),
        local_offset,
    );
    let services = services::AppServices {
        agents: Arc::clone(&agents),
        mailbox: Arc::clone(&mailbox),
        commands: Arc::clone(&commands),
        governor,
        storage,
        overlap,
        panic,
        review,
        checkpoints,
        data,
        limits,
        settings: Arc::clone(&settings),
        provider_setup,
        model_catalog,
        memory: memory_stack.memory,
        context: memory_stack.context,
        rules: memory_stack.rules,
        plan,
        embedder: memory_stack.embedder,
        data_dir: config.data_dir,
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
