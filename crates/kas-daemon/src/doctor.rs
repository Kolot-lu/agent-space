//! Minimal CLI health checks (providers + git). Lives here until a shared `DoctorService` exists.

use crate::compose::doctor_connector;
use crate::secrets_backend::SecretsBackend;
use kas_app::{
    AgentConnector, DoctorReport, ProviderAvailability, ProviderHealth, ProviderSetupService,
    ProviderSetupState, SettingsRepo, ToolHealth,
};
use kas_domain::ProviderId;
use kas_providers::ProviderClis;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

/// Runs `check` for every registered provider plus a `git` PATH probe.
///
/// # Errors
/// Returns an error when the connector cannot be built.
pub async fn run_doctor(
    fake_binary: Option<PathBuf>,
    clis: &ProviderClis,
) -> anyhow::Result<DoctorReport> {
    let connector = doctor_connector(fake_binary, None, clis, None)?;
    Ok(collect_report(&connector).await)
}

/// Collects structured provider/tool health using an already-built connector.
pub(crate) async fn collect_report(connector: &dyn AgentConnector) -> DoctorReport {
    collect_report_with_setup(connector, None).await
}

/// Like [`collect_report`], filling `logged_in` / `version` from [`ProviderSetupService`] when given.
/// Compose should pass the shared setup service (no second probe beyond `status`).
pub(crate) async fn collect_report_with_setup(
    connector: &dyn AgentConnector,
    setup: Option<&ProviderSetupService>,
) -> DoctorReport {
    let mut providers = Vec::new();
    for info in connector.providers() {
        if info.availability != ProviderAvailability::Available {
            continue;
        }
        let mut health = connector.check(&info.id).await;
        if let Some(service) = setup {
            enrich_from_setup(&mut health, service).await;
        }
        providers.push(health);
    }

    let tools = vec![match check_git() {
        Ok(version) => ToolHealth {
            name: "git".into(),
            installed: true,
            version: Some(version),
            fix_hint: None,
        },
        Err(message) => ToolHealth {
            name: "git".into(),
            installed: false,
            version: None,
            fix_hint: Some(message),
        },
    }];

    DoctorReport { providers, tools }
}

async fn enrich_from_setup(health: &mut ProviderHealth, setup: &ProviderSetupService) {
    let Ok(status) = setup.status(&health.provider).await else {
        return;
    };
    if let Some(version) = status.version {
        health.version = Some(version);
    }
    health.logged_in = match status.state {
        ProviderSetupState::Ready => Some(true),
        ProviderSetupState::NeedsSignIn => Some(false),
        ProviderSetupState::NotInstalled
        | ProviderSetupState::Found
        | ProviderSetupState::Installing
        | ProviderSetupState::SigningIn
        | ProviderSetupState::Problem => None,
    };
}

/// Formats a report into CLI lines and an overall success flag.
///
/// Overall OK when `git` is installed **and** at least one provider that `supports_mcp`
/// reports as healthy (installed, no problems). Other provider failures are informational.
#[must_use]
pub fn format_report(
    report: &DoctorReport,
    supports_mcp: impl Fn(&ProviderId) -> bool,
) -> (Vec<String>, bool) {
    let mut lines = Vec::new();
    let mut mcp_healthy = false;

    for health in &report.providers {
        lines.push(format_health(health));
        if supports_mcp(&health.provider) && is_provider_healthy(health) {
            mcp_healthy = true;
        }
    }

    let mut git_ok = false;
    for tool in &report.tools {
        if tool.installed {
            let version = tool.version.as_deref().unwrap_or("unknown");
            lines.push(format!("{}: ok ({version})", tool.name));
        } else {
            let hint = tool.fix_hint.as_deref().unwrap_or("not available");
            lines.push(format!("{}: FAIL ({hint})", tool.name));
        }
        if tool.name == "git" {
            git_ok = tool.installed;
        }
    }

    (lines, git_ok && mcp_healthy)
}

/// CLI: formatted lines plus overall success, using the same connector for MCP capability.
/// # Errors
/// Returns an error when the connector cannot be built.
pub async fn run_doctor_cli(fake_binary: Option<PathBuf>) -> anyhow::Result<(Vec<String>, bool)> {
    let backend = SecretsBackend::from_env()?;
    let connector = doctor_connector(
        fake_binary,
        stored_provider_binaries(),
        &ProviderClis::Installed,
        crate::config::default_data_dir()
            .ok()
            .map(|data_dir| data_dir.join(crate::compose::PROVIDERS_DIR)),
    )?;
    let report = collect_report(&connector).await;
    let (mut lines, ok) = format_report(&report, |id| connector.supports_mcp(id));
    lines.extend(crate::doctor_env::env_deny_lines(&connector.providers()));
    lines.extend(crate::doctor_secrets::redaction_lines(backend).await);
    if let Some(line) = data_safety_line() {
        lines.push(line);
    }
    lines.push(semantic_search_line().await);
    if let Some(line) = resources_line().await {
        lines.push(line);
    }
    lines.extend(crate::doctor_storage::storage_lines().await);
    Ok((lines, ok))
}

/// Doctor line for the current device profile, hardware and background gate.
pub(crate) async fn resources_line() -> Option<String> {
    let data_dir = crate::config::default_data_dir().ok()?;
    resources_line_for(&data_dir).await
}

/// Same as [`resources_line`] for a given data directory (tests pass a temp dir).
pub(crate) async fn resources_line_for(data_dir: &std::path::Path) -> Option<String> {
    let settings = doctor_settings(data_dir)?;
    let probe = kas_runtime::SysinfoHostProbe::new().ok()?;
    let bus = kas_app::BroadcastEventBus::shared(1);
    let governor = crate::compose::load_resource_governor(
        bus,
        settings,
        std::sync::Arc::new(probe) as std::sync::Arc<dyn kas_app::HostProbe>,
    )
    .await
    .ok()?;
    Some(format_resources_line(&governor.view()))
}

fn doctor_settings(data_dir: &std::path::Path) -> Option<std::sync::Arc<dyn SettingsRepo>> {
    let path = data_dir.join("kas.db");
    let store = if path.is_file() {
        kas_store::open(&path).ok()?
    } else {
        kas_store::open_in_memory().ok()?
    };
    Some(std::sync::Arc::new(store.settings()))
}

/// Formats [`kas_app::ResourceView`] as the Doctor resources line.
#[must_use]
pub(crate) fn format_resources_line(view: &kas_app::ResourceView) -> String {
    let ram_gb = view.facts.ram_total_bytes / (1 << 30);
    let background = match &view.background {
        kas_app::BackgroundGate::Run { .. } => "background on".to_owned(),
        kas_app::BackgroundGate::Paused { reason } => {
            format!("background paused ({})", doctor_pause_reason(reason))
        }
    };
    format!(
        "Resources: {} ({}) · {} CPUs · {ram_gb} GB · heavy cap {} · {background}",
        view.budget.profile.as_str(),
        view.budget.source.as_str(),
        view.facts.logical_cpus,
        view.budget.heavy_cap,
    )
}

fn doctor_pause_reason(reason: &kas_app::PauseReason) -> &'static str {
    match reason {
        kas_app::PauseReason::OnBattery => "on battery",
        kas_app::PauseReason::CpuBusy { .. } => "CPU busy",
        kas_app::PauseReason::MemoryLow { .. } => "memory low",
        kas_app::PauseReason::HeavyRunning { .. } => "heavy running",
    }
}

/// Doctor line for the persisted semantic-search flag and local model state.
pub(crate) async fn semantic_search_line() -> String {
    match crate::config::default_data_dir() {
        Ok(data_dir) => semantic_search_line_for(&data_dir).await,
        Err(_) => "Semantic search: off".to_owned(),
    }
}

/// Same as [`semantic_search_line`] for a given data directory (tests pass a temp dir).
pub(crate) async fn semantic_search_line_for(data_dir: &std::path::Path) -> String {
    let embedder =
        kas_embed::LocalEmbedder::new(crate::memory_settings::local_embedder_config(data_dir));
    let enabled = crate::memory_settings::load_semantic_search(data_dir);
    semantic_line(enabled, &embedder).await
}

/// The line for a saved switch and the embedder of this computer.
pub(crate) async fn semantic_line(enabled: bool, embedder: &kas_embed::LocalEmbedder) -> String {
    if !enabled && embedder.is_available() {
        return "Semantic search: off".to_owned();
    }
    format_semantic_status(&kas_app::ports::Embedder::status(embedder).await)
}

fn format_semantic_status(status: &kas_app::ports::EmbedderStatus) -> String {
    match status {
        kas_app::ports::EmbedderStatus::Disabled => "Semantic search: off".to_owned(),
        kas_app::ports::EmbedderStatus::Unavailable => {
            "Semantic search: not available on this computer; keyword search still works".to_owned()
        }
        kas_app::ports::EmbedderStatus::NotDownloaded => {
            "Semantic search: on (model not downloaded)".to_owned()
        }
        kas_app::ports::EmbedderStatus::Downloading { .. } => {
            "Semantic search: downloading".to_owned()
        }
        kas_app::ports::EmbedderStatus::Ready => "Semantic search: ready".to_owned(),
        kas_app::ports::EmbedderStatus::Failed { reason } => {
            format!("Semantic search: failed: {reason}")
        }
    }
}

fn data_safety_line() -> Option<String> {
    let data_dir = crate::config::default_data_dir().ok()?;
    let db_path = data_dir.join("kas.db");
    let schema = if db_path.is_file() {
        match kas_store::Store::try_open(&db_path) {
            Ok(_) => kas_store::SCHEMA_VERSION,
            Err(kas_store::StoreError::SchemaTooNew { found, .. }) => found,
            Err(_) => return None,
        }
    } else {
        kas_store::SCHEMA_VERSION
    };
    let items = kas_store::SqliteBackupStore::offline(data_dir)
        .list()
        .ok()?;
    let newest = items.first();
    match newest {
        Some(info) => {
            let age_secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs())
                .saturating_sub(u64::try_from(info.created_at).unwrap_or(0));
            Some(format!(
                "data: schema {schema}, {} backup(s), newest {}s ago ({})",
                items.len(),
                age_secs,
                info.reason.as_str()
            ))
        }
        None => Some(format!("data: schema {schema}, 0 backups")),
    }
}

/// Opens the app database when it already exists so doctor uses the chosen binaries.
///
/// Missing database is not an error: resolution falls back to the usual PATH lookup.
fn stored_provider_binaries() -> Option<Arc<dyn SettingsRepo>> {
    let data_dir = crate::config::default_data_dir().ok()?;
    let path = data_dir.join("kas.db");
    if !path.is_file() {
        return None;
    }
    let store = kas_store::open(&path).ok()?;
    Some(Arc::new(store.settings()))
}

fn is_provider_healthy(health: &ProviderHealth) -> bool {
    health.installed && health.problems.is_empty()
}

fn format_health(health: &ProviderHealth) -> String {
    // A CLI the user never installed is not a fault.
    if !health.installed {
        let line = format!("provider {}: not installed", health.provider);
        return match &health.fix_hint {
            Some(hint) => format!("{line}, hint={hint}"),
            None => line,
        };
    }
    let status = if is_provider_healthy(health) {
        "ok"
    } else {
        "FAIL"
    };
    let mut parts = vec![format!("provider {}: {status}", health.provider)];
    if let Some(version) = &health.version {
        parts.push(format!("version={version}"));
    }
    if let Some(logged_in) = health.logged_in {
        parts.push(format!("logged_in={logged_in}"));
    }
    if !health.problems.is_empty() {
        parts.push(format!("problems={}", health.problems.join("; ")));
    }
    if let Some(hint) = &health.fix_hint {
        parts.push(format!("hint={hint}"));
    }
    parts.join(", ")
}

/// Minimum git version required for `merge-tree --write-tree` (review & merge).
const MIN_GIT_VERSION: (u32, u32, u32) = (2, 38, 0);

fn check_git() -> Result<String, String> {
    let output = Command::new("git")
        .arg("--version")
        .output()
        .map_err(|err| format!("not on PATH: {err}"))?;
    if !output.status.success() {
        return Err("git --version failed".to_owned());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let trimmed = text.trim().to_owned();
    let version = parse_git_version(&trimmed)
        .ok_or_else(|| format!("could not parse git version from `{trimmed}`; need git 2.38+"))?;
    if version < MIN_GIT_VERSION {
        return Err(format!(
            "git 2.38+ required for review & merge (found {}.{}.{})",
            version.0, version.1, version.2
        ));
    }
    Ok(trimmed)
}

/// Parses `git version X.Y.Z…` into `(X, Y, Z)`.
fn parse_git_version(text: &str) -> Option<(u32, u32, u32)> {
    let rest = text.strip_prefix("git version ")?;
    let mut parts = rest.split(|ch: char| !ch.is_ascii_digit());
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    Some((major, minor, patch))
}

#[cfg(test)]
mod git_version_tests {
    use super::{MIN_GIT_VERSION, parse_git_version};

    #[test]
    fn parses_plain_and_apple_git() {
        assert_eq!(parse_git_version("git version 2.55.0"), Some((2, 55, 0)));
        assert_eq!(
            parse_git_version("git version 2.39.3 (Apple Git-146)"),
            Some((2, 39, 3))
        );
        assert!(parse_git_version("git version 2.37.0").unwrap() < MIN_GIT_VERSION);
        assert!(parse_git_version("git version 2.38.0").unwrap() >= MIN_GIT_VERSION);
    }
}
