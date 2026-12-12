//! Build [`Deps`] and [`UiServer`] from concrete adapters.

use crate::config::Config;
use crate::system::{UuidV7IdGen, WallClock, shared_bus};
use as_app::{AgentService, Deps, MailboxService, NoopDeliverer};
use as_domain::ProviderId;
use as_providers::{AcpConnector, ProviderRegistry};
use as_runtime::GitWorkspace;
use as_server::UiServer;
use as_store::Store;
use std::path::{Path, PathBuf};
use std::sync::Arc;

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

/// Wired dependency bundle and UI server ready to bind.
pub struct Composed {
    /// Application ports for services and tests.
    pub deps: Deps,
    /// Axum UI WebSocket server (call [`UiServer::router`] then bind).
    pub server: UiServer,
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

/// Opens SQLite, builds [`Deps`] with store/runtime/provider adapters, recovers in-flight
/// agent statuses, and builds a [`UiServer`].
///
/// Installs a real [`AcpConnector`] so spawn can light up. Crash recovery runs once here
/// before the UI server binds.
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
    let deps = Deps {
        projects: Arc::new(store.projects()),
        agents: Arc::new(store.agents()),
        tasks: Arc::new(store.tasks()),
        messages: Arc::new(store.messages()),
        permissions: Arc::new(store.permissions()),
        event_log: Arc::new(store.event_log()),
        connector: Arc::new(connector),
        workspace: Arc::new(workspace),
        bus: shared_bus(),
        clock: Arc::new(WallClock),
        ids: Arc::new(UuidV7IdGen),
    };
    let mailbox = MailboxService::new(deps.clone(), Arc::new(NoopDeliverer));
    let agents = AgentService::new(deps.clone(), mailbox);
    let recovered = agents
        .recover_after_crash()
        .await
        .map_err(|err| anyhow::anyhow!("crash recovery: {err}"))?;
    tracing::info!(
        count = recovered.len(),
        "crash recovery: transitioned in-flight agents to Stopped"
    );
    let server = UiServer::new(deps.clone(), config.ui_token);
    Ok(Composed { deps, server })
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
