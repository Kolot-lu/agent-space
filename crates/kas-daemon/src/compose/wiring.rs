//! Adapter wiring helpers used by [`super::compose`].

use crate::fake_binary::{fake_binary_available, resolve_fake_binary};
use crate::system::{UuidV7IdGen, WallClock, shared_bus};
use kas_app::{
    Deps, ProviderAuthPorts, ProviderInstallPorts, ProviderSetupService, SecretStore, SettingsRepo,
    SettingsService,
};
use kas_domain::{ModelChoice, ModelDefaults, ProviderId};
use kas_mcp::{McpApp, McpSurface, TokenMcpAccess, TokenRegistry};
use kas_providers::{
    AcpConnector, CliProviderAuth, ProfileProviderSetup, ProviderInstallPlanner,
    ProviderLaunchPrep, ProviderRegistry, SearchRoots,
};
use kas_runtime::{
    FsAttachmentFiles, FsProjectAssets, GitFolderScanner, GitWorkspace, HttpArtifactFetcher,
    SystemUrlOpener,
};
use kas_store::Store;
use rmcp::transport::StreamableHttpServerConfig;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::UtcOffset;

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
        Arc::clone(&services.checkpoints),
        Arc::clone(&services.limits),
        Arc::clone(&services.memory),
        Arc::clone(&services.context),
        services.local_offset,
    )
    .with_plan(Arc::clone(&services.plan))
    .with_rules(Arc::clone(&services.rules));
    // Legacy session mode (the rmcp default) so `initialize` issues `Mcp-Session-Id`:
    // Claude Code's streamable-HTTP client reports "failed to connect" without it.
    // No SSE keep-alive pings, so finite POST bodies complete.
    let mcp_config = StreamableHttpServerConfig::default().with_sse_keep_alive(None);
    McpSurface::new(mcp_tokens, mcp_app).with_config(mcp_config)
}

pub(super) fn build_provider_setup(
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
) -> Deps {
    Deps {
        projects: Arc::new(store.projects()),
        agents: Arc::new(store.agents()),
        tasks: Arc::new(store.tasks()),
        messages: Arc::new(store.messages()),
        permissions: Arc::new(store.permissions()),
        identity_undo: Arc::new(store.identity_undo()),
        limit_timers: Arc::new(store.limit_timers()),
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
        launch: Arc::new(ProviderLaunchPrep::new(settings, secrets, roots)),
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
        .map(Arc::new)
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

pub(super) fn build_registry(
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
