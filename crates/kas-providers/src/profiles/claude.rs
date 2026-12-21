//! Claude provider profile: launches `claude-agent-acp` (ACP adapter for Claude Code).
//!
//! # Binary resolution
//!
//! 1. `KAS_CLAUDE_ACP` — absolute path override (tests / custom installs).
//! 2. `claude-agent-acp` on `PATH`.
//! 3. `./node_modules/.bin/claude-agent-acp` relative to the process cwd (local `npm i
//!    @agentclientprotocol/claude-agent-acp`).
//!
//! Install globally with `npm i -g @agentclientprotocol/claude-agent-acp`, or use `npx
//! @agentclientprotocol/claude-agent-acp` as a one-off (then set `KAS_CLAUDE_ACP`
//! to the resolved binary). The adapter drives the user's `claude` CLI; when
//! `CLAUDE_CODE_EXECUTABLE` is set in the parent environment it is passed through.
//!
//! # Session config (`session/set_config_option`)
//!
//! After `session/new`, the connector applies:
//! - `configId=model` ← [`claude_model_config_value`] (`ModelChoice.model` as string)
//! - `configId=mode` ← [`claude_mode_config_value`] (`PermissionMode` → Claude mode id)
//!
//! Claude modes: `default` (Manual prompts), `acceptEdits`, `plan`, `auto`,
//! `bypassPermissions`. Domain [`PermissionMode`] maps to the first three product modes.

use crate::catalog::ModelCatalogEntry;
use crate::limits::LimitDialect;
use crate::profile::{CheckCommand, ProviderCapabilities, ProviderProfile};
use crate::profiles::health::{
    finish_login_probe, installed_health, live_provider_check_allowed, missing_binary_health,
    skip_live_login,
};
use crate::profiles::path_util::{
    find_on_path, probe_version, resolve_binary, resolve_env_override,
};
use kas_app::EnvDenyStyle;
use kas_domain::{DomainError, ModelId, PermissionMode, ProviderId};
use std::collections::BTreeMap;
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

const BINARY_NAME: &str = "claude-agent-acp";
const OVERRIDE_ENV: &str = "KAS_CLAUDE_ACP";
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
        // Capabilities observed for Claude ACP: MCP + session/load work; terminal/create unused;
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
                .with_login_fix_hint("run `claude login` then check again")
                .with_capabilities(
                    ProviderCapabilities::none()
                        .with_mcp(true)
                        .with_load(true)
                        .with_limit_dialect(LimitDialect::Claude)
                        .with_skills_dir(Some(".claude/skills"))
                        .with_env_deny(Some(EnvDenyStyle::ClaudeSettings))
                        .with_extra_dirs(true),
                )
                .with_fallback_models(claude_fallback_models()?),
        )
    }
}

/// Stable short model ids from ACP `configOptions` recordings (no live CLI).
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

/// Maps [`ModelChoice::model`](kas_domain::ModelChoice) onto the Claude ACP `model` config value.
///
/// Claude ACP uses short ids such as `haiku`; pass through the domain model string unchanged.
#[must_use]
pub(crate) fn claude_model_config_value(model: &ModelId) -> String {
    model.as_str().to_owned()
}

/// Locates `claude-agent-acp` without spawning Claude itself.
#[must_use]
pub fn resolve_claude_acp_binary() -> Option<PathBuf> {
    if let Some(path) = resolve_env_override(OVERRIDE_ENV) {
        return Some(path);
    }
    if let Some(path) = find_on_path(BINARY_NAME) {
        return Some(path);
    }
    let local = PathBuf::from("node_modules").join(".bin").join(BINARY_NAME);
    local.is_file().then_some(local)
}

/// Health check for the Claude profile: adapter presence, optional version, gated login.
///
/// `binary` is the path (or bare name) stored on the profile. Existence is checked without
/// spawning the Claude CLI; login runs only when [`LIVE_PROVIDER_CHECK_ENV`] is `1`.
#[must_use]
pub(crate) async fn check_claude(
    provider: &ProviderId,
    binary: &Path,
    chosen: Option<&Path>,
) -> kas_app::ProviderHealth {
    let resolved = resolve_binary(binary, BINARY_NAME).or_else(resolve_claude_acp_binary);
    let Some(binary) = resolved else {
        return missing_binary_health(
            provider.clone(),
            format!("`{BINARY_NAME}` not found"),
            "install with `npm i -g @agentclientprotocol/claude-agent-acp` (or local npm i) \
             and ensure `claude` is logged in"
                .to_owned(),
        );
    };
    let version = probe_version(&binary);
    let (logged_in, problems, fix_hint) = if live_provider_check_allowed() {
        let cli = crate::setup::resolve_chosen_or_existing(chosen, find_on_path("claude"));
        finish_login_probe(
            probe_claude_login(cli).await,
            "claude CLI reports not logged in",
            "run `claude login` then check again",
            "run `claude auth status` / `claude login`",
        )
    } else {
        skip_live_login()
    };
    installed_health(provider.clone(), version, logged_in, problems, fix_hint)
}

async fn probe_claude_login(binary: Option<PathBuf>) -> Result<bool, String> {
    let claude = binary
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

/// Login and account fields from `claude auth status` (JSON or a `loggedIn:` line).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClaudeAuth {
    /// Whether the CLI reports a subscription login.
    pub logged_in: bool,
    /// Account email, when present.
    pub email: Option<String>,
    /// `planTier`, otherwise `subscriptionType`.
    pub plan: Option<String>,
}

/// Parses login from `claude auth status` text (JSON or `loggedIn: true/false`).
pub(crate) fn parse_claude_auth(text: &str) -> Option<ClaudeAuth> {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(text.trim()) {
        let logged_in = value
            .get("loggedIn")
            .or_else(|| value.get("logged_in"))
            .and_then(serde_json::Value::as_bool);
        if let Some(logged_in) = logged_in {
            return Some(ClaudeAuth {
                logged_in,
                email: json_string(&value, "email"),
                plan: json_string(&value, "planTier")
                    .or_else(|| json_string(&value, "subscriptionType")),
            });
        }
    }
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("loggedin") || lower.contains("logged_in") || lower.contains("logged in")
        {
            if lower.contains("true") {
                return Some(ClaudeAuth {
                    logged_in: true,
                    email: None,
                    plan: None,
                });
            }
            if lower.contains("false") {
                return Some(ClaudeAuth {
                    logged_in: false,
                    email: None,
                    plan: None,
                });
            }
        }
    }
    None
}

fn parse_logged_in(text: &str) -> Option<bool> {
    parse_claude_auth(text).map(|auth| auth.logged_in)
}

fn json_string(value: &serde_json::Value, field: &str) -> Option<String> {
    value
        .get(field)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kas_domain::ModelId;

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
        let auth = parse_claude_auth(include_str!(
            "../../tests/fixtures/setup/claude_auth_logged_in.json"
        ))
        .expect("fixture");
        assert!(auth.logged_in);
        assert_eq!(auth.email.as_deref(), Some("user@example.com"));
        assert_eq!(auth.plan.as_deref(), Some("pro"));
        let logged_out = parse_claude_auth(include_str!(
            "../../tests/fixtures/setup/claude_auth_logged_out.json"
        ))
        .expect("fixture");
        assert!(!logged_out.logged_in);
        assert!(logged_out.email.is_none());
    }

    #[test]
    fn profile_capabilities_match_recordings() {
        let profile = ProviderProfile::claude().expect("claude");
        profile.assert_mcp_load_capabilities();
        assert_eq!(profile.skills_dir(), Some(".claude/skills"));
        assert_eq!(
            profile.capabilities().env_deny(),
            Some(EnvDenyStyle::ClaudeSettings)
        );
        assert!(profile.capabilities().extra_dirs());
    }
}
