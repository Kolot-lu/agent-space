//! Adapter wiring helpers used by [`super::compose`].

use super::HostOpts;
use super::PROVIDERS_DIR;
use super::registry::build_registry;
use crate::config::Config;
use crate::fake_binary::resolve_fake_binary;
use crate::system::{UuidV7IdGen, WallClock, shared_bus};
use kas_app::{
    Deps, EnvGuardFiles, ProviderAuthPorts, ProviderInstallPorts, ProviderSetupService,
    SecretStore, SettingsRepo, SettingsService,
};
use kas_domain::{ModelChoice, ModelDefaults, ProviderId};
use kas_mcp::{McpApp, McpSurface, TokenMcpAccess, TokenRegistry};
use kas_providers::ProviderClis;
use kas_providers::{
    AcpConnector, CliProviderAuth, ProfileProviderSetup, ProviderInstallPlanner,
    ProviderLaunchPrep, ProviderRegistry, SearchRoots,
};
use kas_runtime::{
    FsAttachmentFiles, FsEnvGuardFiles, FsProjectAssets, GitFolderScanner, GitWorkspace,
    HttpArtifactFetcher, ProcessTreeSpawner, SystemUrlOpener,
};
use kas_store::Store;
use rmcp::transport::StreamableHttpServerConfig;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Host adapters, connector and [`Deps`] built after the store opens.
pub(super) struct Host {
    pub settings_repo: Arc<dyn SettingsRepo>,
    pub secrets: Arc<dyn SecretStore>,
    pub roots: SearchRoots,
    /// Only real CLIs: a test's stand-in CLI needs no adapter.
    pub report_missing_adapter: bool,
    pub fallback: ModelDefaults,
    pub connector: Arc<AcpConnector>,
    /// Starts every provider process; [`ProcessTreeSpawner::kill_all`] runs on shutdown.
    pub processes: ProcessTreeSpawner,
    /// `processes` as provider code sees it (see [`kas_providers::ProviderClis`]).
    pub provider_spawner: Arc<dyn kas_app::ProcessSpawner>,
    pub mcp_tokens: Arc<TokenRegistry>,
    pub deps: Deps,
    pub preview_ports: Option<kas_app::PreviewPorts>,
}

/// Builds secrets, the provider registry, MCP access and application [`Deps`].
///
/// # Errors
/// Returns workspace, asset, registry or default-model failures.
pub(super) fn prepare_host(
    config: &Config,
    store: &Store,
    bound_addr: SocketAddr,
    opts: HostOpts,
) -> anyhow::Result<Host> {
    let settings_repo: Arc<dyn SettingsRepo> = Arc::new(store.settings());
    let secrets: Arc<dyn SecretStore> = match opts.secrets {
        Some(store) => store,
        None => config.secrets_backend.open(&config.data_dir)?,
    };
    let roots = opts.provider_clis.search_roots();
    let workspace = GitWorkspace::new(config.worktrees_dir())
        .map_err(|err| anyhow::anyhow!("git workspace: {err}"))?;
    let fake_bin = opts.fake_binary.unwrap_or_else(resolve_fake_binary);
    let script = resolve_fake_script(&config.data_dir, opts.fake_script)?;
    let processes = ProcessTreeSpawner::new();
    let registry = build_registry(
        fake_bin,
        Some(script),
        opts.local_offset,
        opts.fake_skills_dir,
        &opts.provider_clis,
    )?;
    let provider_spawner = opts.provider_clis.guard(Arc::new(processes.clone()));
    let providers_root = config.data_dir.join(PROVIDERS_DIR);
    let registry = registry
        .with_spawner(Arc::clone(&provider_spawner))
        .with_providers_root(providers_root.clone());
    let fallback = default_model_defaults(&registry, &config.provider_default)?;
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
    let mut deps = app_deps(
        store,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        mcp,
        workspace,
        project_assets,
        attachment_files,
        Arc::clone(&settings_repo),
        Arc::clone(&secrets),
        roots.clone(),
        providers_root,
    );
    super::redaction::install(&mut deps, store, Arc::clone(&secrets));
    Ok(Host {
        settings_repo,
        secrets,
        roots,
        report_missing_adapter: matches!(opts.provider_clis, ProviderClis::Installed),
        fallback,
        connector,
        processes,
        provider_spawner,
        mcp_tokens,
        deps,
        preview_ports: opts.preview_ports,
    })
}

/// Minimal script so `fake-acp-agent` can complete `session/new` without `FAKE_ACP_SCRIPT`.
const DEFAULT_FAKE_SCRIPT: &str = "{
  \"session_id\": \"fake-default\",
  \"turns\": []
}
";

pub(super) fn build_mcp_surface(
    mcp_tokens: Arc<TokenRegistry>,
    deps: &Deps,
    services: &super::services::AppServices,
) -> McpSurface {
    let mcp_app = McpApp::new(
        deps.clone(),
        Arc::clone(&services.agents),
        Arc::clone(&services.mailbox),
        Arc::clone(&services.commands),
        Arc::clone(&services.governor),
        Arc::clone(&services.storage),
        Arc::clone(&services.overlap),
        Arc::clone(&services.settings),
        Arc::clone(&services.model_catalog),
        Arc::clone(&services.review),
        Arc::clone(&services.merge_queue),
        Arc::clone(&services.checkpoints),
        Arc::clone(&services.limits),
        Arc::clone(&services.memory),
        Arc::clone(&services.context),
        services.local_offset,
    )
    .with_plan(Arc::clone(&services.plan))
    .with_plan_import(Arc::clone(&services.plan_import))
    .with_preview(Arc::clone(&services.preview))
    .with_sessions(Arc::clone(&services.sessions));
    let mcp_app = wire_worker_completion_gate(mcp_app, Arc::clone(&services.rules));
    let gated_reports = Arc::new(
        (*services.reports)
            .clone()
            .with_tasks(mcp_app.tasks().clone()),
    );
    let mcp_app = mcp_app.with_reports(gated_reports);
    let mcp_app = mcp_app.with_autonomy(Arc::clone(&services.autonomy));
    let mcp_app = mcp_app.with_secrets(Arc::clone(&services.secrets));
    let mcp_app = mcp_app.with_changesets(Arc::clone(&services.changesets));
    let mcp_app = mcp_app.with_templates(Arc::clone(&services.templates));
    let mcp_app = mcp_app.with_tooling(Arc::clone(&services.tooling));
    let mcp_app = mcp_app.with_usage(Arc::clone(&services.usage));
    let mcp_app = mcp_app.with_stats(Arc::clone(&services.stats));
    let mcp_app = mcp_app.with_onboarding(Arc::clone(&services.onboarding));
    let mcp_app = mcp_app.with_questions(Arc::clone(&services.questions));
    let mcp_app = mcp_app.with_reviewer(Arc::clone(&services.reviewer));
    let mcp_app = mcp_app.with_forge(Arc::clone(&services.forge));
    // Legacy session mode (the rmcp default) so `initialize` issues `Mcp-Session-Id`:
    // Claude Code's streamable-HTTP client reports "failed to connect" without it.
    // No SSE keep-alive pings, so finite POST bodies complete.
    let mcp_config = StreamableHttpServerConfig::default().with_sse_keep_alive(None);
    McpSurface::new(mcp_tokens, mcp_app).with_config(mcp_config)
}

/// Attaches project rules to MCP tools and gates worker `complete_task` on daemon checks.
fn wire_worker_completion_gate(app: McpApp, rules: Arc<kas_app::RulesService>) -> McpApp {
    app.with_rules(rules)
}

pub(super) fn build_provider_setup(
    deps: &Deps,
    spawner: Arc<dyn kas_app::ProcessSpawner>,
    settings_repo: Arc<dyn SettingsRepo>,
    secrets: Arc<dyn SecretStore>,
    roots: SearchRoots,
    providers_root: std::path::PathBuf,
    report_missing_adapter: bool,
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
            Arc::new({
                let setup =
                    ProfileProviderSetup::new(settings_repo.clone(), roots, Arc::clone(&spawner));
                if report_missing_adapter {
                    setup.with_providers_root(providers_root.clone())
                } else {
                    setup
                }
            }),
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
            Arc::new(CliProviderAuth::new(spawner)),
            Arc::new(SystemUrlOpener::new()),
        )),
    ))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn app_deps(
    store: &Store,
    connector: Arc<dyn kas_app::AgentConnector>,
    mcp: Arc<TokenMcpAccess>,
    workspace: GitWorkspace,
    project_assets: FsProjectAssets,
    attachment_files: FsAttachmentFiles,
    settings: Arc<dyn SettingsRepo>,
    secrets: Arc<dyn SecretStore>,
    roots: SearchRoots,
    providers_root: std::path::PathBuf,
) -> Deps {
    Deps {
        projects: Arc::new(store.projects()),
        agents: Arc::new(store.agents()),
        tasks: Arc::new(store.tasks()),
        messages: Arc::new(store.messages()),
        permissions: Arc::new(store.permissions()),
        identity_undo: Arc::new(store.identity_undo()),
        limit_timers: Arc::new(store.limit_timers()),
        prompt_queue: Arc::new(store.prompt_queue()),
        account_usage: Arc::new(store.account_usage()),
        project_assets: Arc::new(project_assets),
        attachments: Arc::new(store.attachments()),
        attachment_files: Arc::new(attachment_files),
        event_log: Arc::new(store.event_log()),
        connector,
        mcp,
        workspace: Arc::new(workspace),
        folder_scanner: Arc::new(GitFolderScanner::new()),
        bus: shared_bus(),
        clock: Arc::new(WallClock),
        ids: Arc::new(UuidV7IdGen),
        launch: Arc::new(
            ProviderLaunchPrep::new(settings, secrets, roots).with_providers_root(providers_root),
        ),
        env_guard: Arc::new(FsEnvGuardFiles::new()) as Arc<dyn EnvGuardFiles>,
        kas_bin: std::env::current_exe().ok(),
        redaction: Arc::new(std::sync::OnceLock::new()),
        account_usage_refresh: Arc::new(std::sync::OnceLock::new()),
    }
}

pub(super) async fn load_settings(
    store: &Store,
    connector: Arc<dyn kas_app::AgentConnector>,
    bus: Arc<dyn kas_app::EventBus>,
    fallback: ModelDefaults,
) -> anyhow::Result<Arc<SettingsService>> {
    SettingsService::load(Arc::new(store.settings()), connector, bus, fallback)
        .await
        .map(|settings| Arc::new(settings.with_model_catalogs(Arc::new(store.model_catalogs()))))
        .map_err(|err| anyhow::anyhow!("load settings: {err}"))
}

/// Global coordinator/worker defaults from the first catalog model of `provider`.
pub(super) fn default_model_defaults(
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

pub(super) fn resolve_fake_script(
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
