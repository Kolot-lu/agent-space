//! Claude provider profile: launches `claude-agent-acp` (ACP adapter for Claude Code).
//!
//! # Binary resolution
//!
//! 1. `AGENT_SPACE_CLAUDE_ACP` — absolute path override (tests / custom installs).
//! 2. `claude-agent-acp` on `PATH`.
//! 3. `./node_modules/.bin/claude-agent-acp` relative to the process cwd (local `npm i
//!    @agentclientprotocol/claude-agent-acp`).
//!
//! Install globally with `npm i -g @agentclientprotocol/claude-agent-acp`, or use `npx
//! @agentclientprotocol/claude-agent-acp` as a one-off (then set `AGENT_SPACE_CLAUDE_ACP`
//! to the resolved binary). The adapter drives the user's `claude` CLI; when
//! `CLAUDE_CODE_EXECUTABLE` is set in the parent environment it is passed through.
//!
//! # Session config (`session/set_config_option`)
//!
//! After `session/new`, the connector applies:
//! - `configId=model` ← [`claude_model_config_value`] (`ModelChoice.model` as string)
//! - `configId=mode` ← [`claude_mode_config_value`] (`PermissionMode` → Claude mode id)
//!
//! Claude modes (spike S2): `default` (Manual prompts), `acceptEdits`, `plan`, `auto`,
//! `bypassPermissions`. Domain [`PermissionMode`] maps to the first three product modes.

use crate::catalog::ModelCatalogEntry;
use crate::profile::{CheckCommand, ProviderProfile};
use crate::profiles::path_util::{find_on_path, probe_version, resolve_binary};
use as_app::ProviderHealth;
use as_domain::{DomainError, ModelId, PermissionMode, ProviderId};
use std::collections::BTreeMap;
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Env gate for live `claude auth status` during `check_claude`.
///
/// Unit/integration tests must leave this unset so CI never talks to the Claude CLI.
pub const LIVE_PROVIDER_CHECK_ENV: &str = "AGENT_SPACE_ALLOW_LIVE_PROVIDER_CHECK";

const BINARY_NAME: &str = "claude-agent-acp";
const OVERRIDE_ENV: &str = "AGENT_SPACE_CLAUDE_ACP";
const CLAUDE_CODE_EXECUTABLE_ENV: &str = "CLAUDE_CODE_EXECUTABLE";

impl ProviderProfile {
    /// Built-in Claude ACP profile (`claude-agent-acp`).
    ///
    /// Resolves the adapter binary (see module docs). Passes through
    /// `CLAUDE_CODE_EXECUTABLE` when present in the current process environment.
    ///
    /// # Errors
    /// Returns [`DomainError`] if the `claude` provider id fails validation (it should not).
    pub fn claude() -> Result<Self, DomainError> {
        let binary = resolve_claude_acp_binary().unwrap_or_else(|| PathBuf::from(BINARY_NAME));
        let mut env = BTreeMap::new();
        if let Ok(claude_cli) = env::var(CLAUDE_CODE_EXECUTABLE_ENV) {
            env.insert(CLAUDE_CODE_EXECUTABLE_ENV.to_owned(), claude_cli);
        }
        let headless_cli = find_on_path("claude").unwrap_or_else(|| PathBuf::from("claude"));
        // Capabilities from spike S2: MCP + session/load work; terminal/create unused;
        // mid-turn steering not wired.
        Ok(
            Self::new(ProviderId::new("claude")?, binary, Vec::new(), env)
                .with_headless(
                    Some(headless_cli.clone()),
                    vec![
                        "-p".to_owned(),
                        "--output-format".to_owned(),
                        "stream-json".to_owned(),
                    ],
                )
                .with_status_check(CheckCommand::new(
                    headless_cli,
                    vec!["auth".to_owned(), "status".to_owned()],
                ))
                .with_login_fix_hint("run `claude login` then retry Doctor")
                .with_supports_mcp(true)
                .with_supports_load(true)
                .with_fallback_models(claude_fallback_models()?),
        )
    }
}

/// Stable short model ids from spike S2 / ACP `configOptions` (no live CLI).
fn claude_fallback_models() -> Result<Vec<ModelCatalogEntry>, DomainError> {
    Ok(vec![
        ModelCatalogEntry::new(ModelId::new("default")?),
        ModelCatalogEntry::new(ModelId::new("opus")?),
        ModelCatalogEntry::new(ModelId::new("sonnet")?),
        ModelCatalogEntry::new(ModelId::new("haiku")?),
        ModelCatalogEntry::new(ModelId::new("fable")?),
    ])
}

/// Maps domain permission mode onto Claude ACP `session/set_config_option` `mode` values.
#[must_use]
pub(crate) fn claude_mode_config_value(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::Manual => "default",
        PermissionMode::AcceptEdits => "acceptEdits",
        PermissionMode::Auto => "auto",
    }
}

/// Maps [`ModelChoice::model`](as_domain::ModelChoice) onto the Claude ACP `model` config value.
///
/// Spike S2 used short ids such as `haiku`; pass through the domain model string unchanged.
#[must_use]
pub(crate) fn claude_model_config_value(model: &ModelId) -> String {
    model.as_str().to_owned()
}

/// Locates `claude-agent-acp` without spawning Claude itself.
#[must_use]
pub fn resolve_claude_acp_binary() -> Option<PathBuf> {
    if let Ok(override_path) = env::var(OVERRIDE_ENV) {
        let path = PathBuf::from(override_path);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Some(path) = find_on_path(BINARY_NAME) {
        return Some(path);
    }
    let local = PathBuf::from("node_modules").join(".bin").join(BINARY_NAME);
    if local.is_file() {
        return Some(local);
    }
    None
}

/// Health check for the Claude profile: adapter presence, optional version, gated login.
///
/// `binary` is the path (or bare name) stored on the profile. Existence is checked without
/// spawning the Claude CLI; login runs only when [`LIVE_PROVIDER_CHECK_ENV`] is `1`.
#[must_use]
pub(crate) async fn check_claude(provider: &ProviderId, binary: &Path) -> ProviderHealth {
    let resolved = resolve_binary(binary, BINARY_NAME).or_else(resolve_claude_acp_binary);
    let Some(binary) = resolved else {
        return ProviderHealth {
            provider: provider.clone(),
            installed: false,
            version: None,
            logged_in: None,
            problems: vec![format!(
                "`{BINARY_NAME}` not found on PATH, cwd `node_modules/.bin`, or `{OVERRIDE_ENV}`"
            )],
            fix_hint: Some(
                "install with `npm i -g @agentclientprotocol/claude-agent-acp` (or local npm i) \
                 and ensure `claude` is logged in"
                    .to_owned(),
            ),
        };
    };
    let version = probe_version(&binary);
    let mut problems = Vec::new();
    let mut fix_hint = None;
    let logged_in = if live_check_allowed() {
        match probe_claude_login().await {
            Ok(logged_in) => {
                if !logged_in {
                    problems.push("claude CLI reports not logged in".to_owned());
                    fix_hint = Some("run `claude login` then retry Doctor".to_owned());
                }
                Some(logged_in)
            }
            Err(message) => {
                problems.push(message);
                fix_hint = Some("run `claude auth status` / `claude login`".to_owned());
                None
            }
        }
    } else {
        problems.push(format!(
            "live login check skipped (set `{LIVE_PROVIDER_CHECK_ENV}=1` to run `claude auth status`)"
        ));
        None
    };
    ProviderHealth {
        provider: provider.clone(),
        installed: true,
        version,
        logged_in,
        problems,
        fix_hint,
    }
}

fn live_check_allowed() -> bool {
    matches!(env::var(LIVE_PROVIDER_CHECK_ENV).as_deref(), Ok("1"))
}

async fn probe_claude_login() -> Result<bool, String> {
    let claude = find_on_path("claude")
        .ok_or_else(|| "`claude` CLI not found on PATH (needed for auth status)".to_owned())?;
    let result = tokio::task::spawn_blocking(move || {
        Command::new(&claude).args(["auth", "status"]).output()
    })
    .await
    .map_err(|err| format!("auth status join failed: {err}"))?
    .map_err(|err| format!("failed to run `claude auth status`: {err}"))?;
    let stdout = String::from_utf8_lossy(&result.stdout);
    let stderr = String::from_utf8_lossy(&result.stderr);
    let combined = format!("{stdout}\n{stderr}");
    parse_logged_in(&combined).ok_or_else(|| {
        format!(
            "could not parse login from `claude auth status` (exit {:?})",
            result.status.code()
        )
    })
}

/// Parses login from `claude auth status` text (JSON or `loggedIn: true/false`).
fn parse_logged_in(text: &str) -> Option<bool> {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(text.trim()) {
        if let Some(flag) = value.get("loggedIn").and_then(serde_json::Value::as_bool) {
            return Some(flag);
        }
        if let Some(flag) = value.get("logged_in").and_then(serde_json::Value::as_bool) {
            return Some(flag);
        }
    }
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("loggedin") || lower.contains("logged_in") || lower.contains("logged in")
        {
            if lower.contains("true") {
                return Some(true);
            }
            if lower.contains("false") {
                return Some(false);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use as_domain::ModelId;

    #[test]
    fn maps_permission_modes() {
        assert_eq!(claude_mode_config_value(PermissionMode::Manual), "default");
        assert_eq!(
            claude_mode_config_value(PermissionMode::AcceptEdits),
            "acceptEdits"
        );
        assert_eq!(claude_mode_config_value(PermissionMode::Auto), "auto");
    }

    #[test]
    fn maps_model_id() {
        let model = ModelId::new("haiku").expect("model");
        assert_eq!(claude_model_config_value(&model), "haiku");
    }

    #[test]
    fn parses_logged_in_json() {
        assert_eq!(parse_logged_in(r#"{"loggedIn": true}"#), Some(true));
        assert_eq!(parse_logged_in("loggedIn: false"), Some(false));
    }

    #[test]
    fn profile_capabilities_from_spike() {
        let profile = ProviderProfile::claude().expect("claude");
        assert!(profile.supports_mcp());
        assert!(profile.supports_load());
        assert!(!profile.supports_terminal());
        assert!(!profile.supports_steering());
    }
}
