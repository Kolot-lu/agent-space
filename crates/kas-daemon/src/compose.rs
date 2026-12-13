//! Build [`Deps`] and the shared service graph, then mount `/ui` and `/mcp` on it.

use crate::config::Config;
use crate::doctor::collect_report;
use crate::system::{UuidV7IdGen, WallClock, shared_bus};
use kas_app::{
    AgentService, CoordinatorService, Deps, MailboxService, SettingsService, build_agent_graph,
};
use kas_domain::{ModelChoice, ModelDefaults, ModelId, ProviderId};
use kas_mcp::{McpApp, McpSurface, TokenMcpAccess, TokenRegistry};
use kas_providers::{AcpConnector, ProviderRegistry};
use kas_runtime::GitWorkspace;
use kas_server::{DoctorRunner, UiServer};
use kas_store::Store;
use rmcp::transport::StreamableHttpServerConfig;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::net::TcpListener;

/// Minimal script so `fake-acp-agent` can complete `session/new` without `FAKE_ACP_SCRIPT`.
const DEFAULT_FAKE_SCRIPT: &str = "{\n  \"session_id\": \"fake-default\",\n  \"turns\": []\n}\n";

/// Inputs for wiring the daemon stack (tests pass a temp `data_dir`).
#[derive(Debug, Clone)]
pub struct ComposeOptions {
    /// Config (paths, token, provider).
    pub config: Config,
    /// Optional override for the `fake-acp-agent` binary path.
    pub fake_binary: Option<PathBuf>,
    /// Optional override for the fake agent JSON script (`FAKE_ACP_SCRIPT`).
    /// When unset, a default script is written under `data_dir`.
    pub fake_script: Option<PathBuf>,
}

/// Wired dependency bundle and services, ready to mount and serve.
pub struct Composed {
    /// Application ports for services and tests.
    pub deps: Deps,
    /// Process-wide agent lifecycle/live-session service, shared by `/ui` and `/mcp`.
    pub agents: Arc<AgentService>,
    /// Process-wide mailbox service, shared by `/ui` and `/mcp`.
    pub mailbox: Arc<MailboxService>,
    /// Process-wide model-defaults service, shared by `/ui` and `/mcp`.
    pub settings: Arc<SettingsService>,
    /// Bearer-token registry `/mcp` authenticates against; register a spawned agent's token
    /// here before it connects (same registry `McpSurface` resolves against).
    pub mcp_tokens: Arc<TokenRegistry>,
    /// Listener already bound to `config.bind_addr`; its address is the same one baked into
    /// every `McpEndpoint` issued through `deps.mcp` (see [`compose`] for why binding happens
    /// here rather than after this call returns).
    pub listener: TcpListener,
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

/// Resolves `fake-acp-agent`: next to this executable, else bare name on `PATH`.
#[must_use]
pub fn resolve_fake_binary() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let candidate = fake_binary_candidate(dir);
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from(fake_binary_name())
}

fn fake_binary_name() -> &'static str {
    if cfg!(windows) {
        "fake-acp-agent.exe"
    } else {
        "fake-acp-agent"
    }
}

fn fake_binary_candidate(dir: &Path) -> PathBuf {
    dir.join(fake_binary_name())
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
pub async fn compose(options: ComposeOptions) -> anyhow::Result<Composed> {
    let ComposeOptions {
        config,
        fake_binary,
        fake_script,
    } = options;
    std::fs::create_dir_all(&config.data_dir).map_err(|source| {
        anyhow::anyhow!("create data dir {}: {source}", config.data_dir.display())
    })?;
    let listener = TcpListener::bind(config.bind_addr)
        .await
        .map_err(|err| anyhow::anyhow!("bind {}: {err}", config.bind_addr))?;
    let bound_addr = listener
        .local_addr()
        .map_err(|err| anyhow::anyhow!("resolve bound address: {err}"))?;
    let store = Store::open(&config.db_path()).map_err(|err| anyhow::anyhow!("{err}"))?;
    let workspace = GitWorkspace::new(config.worktrees_dir())
        .map_err(|err| anyhow::anyhow!("git workspace: {err}"))?;
    let fake_bin = fake_binary.unwrap_or_else(resolve_fake_binary);
    let script = resolve_fake_script(&config.data_dir, fake_script)?;
    let connector = AcpConnector::new(build_registry(
        &config.provider_default,
        fake_bin,
        Some(script),
    )?);
    let mcp_tokens = Arc::new(TokenRegistry::new());
    let mcp = Arc::new(TokenMcpAccess::new(
        Arc::clone(&mcp_tokens),
        format!("http://{bound_addr}/mcp"),
    ));
    let deps = Deps {
        projects: Arc::new(store.projects()),
        agents: Arc::new(store.agents()),
        tasks: Arc::new(store.tasks()),
        messages: Arc::new(store.messages()),
        permissions: Arc::new(store.permissions()),
        event_log: Arc::new(store.event_log()),
        connector: Arc::new(connector),
        mcp,
        workspace: Arc::new(workspace),
        bus: shared_bus(),
        clock: Arc::new(WallClock),
        ids: Arc::new(UuidV7IdGen),
    };
    let (agents, mailbox) = build_agent_graph(deps.clone());
    let recovered = agents
        .recover_after_crash()
        .await
        .map_err(|err| anyhow::anyhow!("crash recovery: {err}"))?;
    tracing::info!(
        count = recovered.len(),
        "crash recovery: transitioned in-flight agents to Stopped"
    );
    let settings = load_settings(&store, &config.provider_default).await?;
    let coordinator = Arc::new(CoordinatorService::new(
        deps.clone(),
        Arc::clone(&agents),
        Arc::clone(&mailbox),
        Arc::clone(&settings),
    ));
    let mcp_app = McpApp::new(
        deps.clone(),
        Arc::clone(&agents),
        Arc::clone(&mailbox),
        Arc::clone(&settings),
    );
    // Non-legacy, JSON responses: a single local trusted daemon has no need for the SSE
    // session-resumption machinery legacy streamable-HTTP clients rely on.
    let mcp_config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_sse_keep_alive(None);
    let mcp_surface = McpSurface::new(Arc::clone(&mcp_tokens), mcp_app).with_config(mcp_config);
    let doctor_connector = Arc::clone(&deps.connector);
    let doctor: DoctorRunner = Arc::new(move || {
        let connector = Arc::clone(&doctor_connector);
        Box::pin(async move { collect_report(connector.as_ref()).await })
    });
    let server = UiServer::new(
        deps.clone(),
        Arc::clone(&agents),
        Arc::clone(&mailbox),
        coordinator,
        doctor,
        config.ui_token,
    );
    Ok(Composed {
        deps,
        agents,
        mailbox,
        settings,
        mcp_tokens,
        listener,
        server,
        mcp: mcp_surface,
    })
}

async fn load_settings(store: &Store, provider: &str) -> anyhow::Result<Arc<SettingsService>> {
    let fallback = default_model_defaults(provider)?;
    SettingsService::load(Arc::new(store.settings()), fallback)
        .await
        .map(Arc::new)
        .map_err(|err| anyhow::anyhow!("load settings: {err}"))
}

/// Global coordinator/worker model default when nothing else overrides it.
///
/// No per-provider model catalog is wired yet (only `fake` is supported this phase), so both
/// roles resolve to the same placeholder model id under the configured provider.
fn default_model_defaults(provider: &str) -> anyhow::Result<ModelDefaults> {
    let choice = ModelChoice {
        provider: ProviderId::new(provider).map_err(|err| anyhow::anyhow!("{err}"))?,
        model: ModelId::new("default").map_err(|err| anyhow::anyhow!("{err}"))?,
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
    provider: &str,
    fake_bin: PathBuf,
    fake_script: Option<PathBuf>,
) -> anyhow::Result<ProviderRegistry> {
    if provider != "fake" {
        anyhow::bail!("unsupported provider `{provider}` (only `fake` is wired in this phase)");
    }
    let mut registry = ProviderRegistry::with_fake(fake_bin)
        .map_err(|err| anyhow::anyhow!("provider registry: {err}"))?;
    if let Some(script) = fake_script {
        let fake_id = ProviderId::new("fake").map_err(|err| anyhow::anyhow!("{err}"))?;
        let profile = registry
            .get(&fake_id)
            .map_err(|err| anyhow::anyhow!("{err}"))?
            .clone()
            .with_script(script);
        registry.insert(profile);
    }
    // Optional: register claude so `doctor` can check it; serve still defaults to fake.
    if let Ok(claude_only) = ProviderRegistry::with_claude()
        && let Ok(claude_id) = ProviderId::new("claude")
        && let Ok(profile) = claude_only.get(&claude_id)
    {
        registry.insert(profile.clone());
    }
    Ok(registry)
}

/// Builds a connector registry for [`crate::run_doctor`] (same profiles as serve).
pub(crate) fn doctor_connector(fake_binary: Option<PathBuf>) -> anyhow::Result<AcpConnector> {
    let fake_bin = fake_binary.unwrap_or_else(resolve_fake_binary);
    Ok(AcpConnector::new(build_registry("fake", fake_bin, None)?))
}
