//! Cursor provider profile: launches `cursor-agent acp`.
//!
//! # Binary resolution
//!
//! 1. `KAS_CURSOR_AGENT` — absolute path override (tests / custom installs).
//! 2. `cursor-agent` on `PATH` (preferred over bare `agent`, which may be another tool).
//!
//! Headless fallback (profile data): `cursor-agent -p --trust --output-format stream-json <prompt>`.
//! Doctor: `cursor-agent status --format json` / fix hint `cursor-agent login`.
//!
//! # Session config (`session/set_config_option`)
//!
//! After `session/new`, the connector applies:
//! - `configId=model` ← [`cursor_model_config_value`]
//! - `configId=mode` ← [`cursor_mode_config_value`] (`PermissionMode` → Cursor mode id)
//!
//! Cursor modes: `agent` / `plan` / `ask`. Model values often need brackets
//! (e.g. `default[]`).

use super::health::{
    finish_login_probe, installed_health, live_provider_check_allowed, missing_binary_health,
    skip_live_login,
};
use super::path_util::{find_on_path, probe_version, resolve_binary, resolve_env_override};
use crate::catalog::ModelCatalogEntry;
use crate::limits::LimitDialect;
use crate::profile::{CheckCommand, ProviderCapabilities, ProviderProfile};
use kas_app::EnvDenyStyle;
use kas_domain::{DomainError, ModelId, PermissionMode, ProviderId, ReasoningEffort};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const BINARY_NAME: &str = "cursor-agent";
const OVERRIDE_ENV: &str = "KAS_CURSOR_AGENT";

impl ProviderProfile {
    /// Built-in Cursor ACP profile (`cursor-agent acp`).
    ///
    /// # Errors
    /// Returns [`DomainError`] if the `cursor` provider id fails validation (it should not).
    pub fn cursor() -> Result<Self, DomainError> {
        let binary = resolve_cursor_agent_binary().unwrap_or_else(|| PathBuf::from(BINARY_NAME));
        // Capabilities observed for Cursor ACP: MCP + session/load work; terminal/create unused;
        // mid-turn steering not wired.
        Ok(Self::new(
            ProviderId::new("cursor")?,
            binary.clone(),
            vec!["acp".to_owned()],
            BTreeMap::new(),
        )
        .with_headless(None, cursor_headless_args())
        .with_status_check(CheckCommand::new(
            binary,
            vec![
                "status".to_owned(),
                "--format".to_owned(),
                "json".to_owned(),
            ],
        ))
        .with_login_fix_hint("run `cursor-agent login` then check again")
        .with_capabilities(
            ProviderCapabilities::none()
                .with_mcp(true)
                .with_load(true)
                .with_limit_dialect(LimitDialect::Cursor)
                .with_env_deny(Some(EnvDenyStyle::CursorIgnore)),
        )
        .with_fallback_models(cursor_fallback_models()?))
    }
}

/// Small static list; full catalogs come from recorded `session/new` discovery.
fn cursor_fallback_models() -> Result<Vec<ModelCatalogEntry>, DomainError> {
    Ok(vec![
        ModelCatalogEntry::new(ModelId::new("default[]")?),
        ModelCatalogEntry::new(ModelId::new("composer-2.5[fast=true]")?),
        ModelCatalogEntry::new(ModelId::new(
            "claude-opus-5-5[context=300k,effort=medium,fast=false]",
        )?)
        .with_reasoning_efforts(vec![ReasoningEffort::new("medium")?]),
    ])
}

/// Maps domain permission mode onto Cursor ACP `session/set_config_option` `mode` values.
#[must_use]
pub(crate) fn cursor_mode_config_value(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::Manual => "ask",
        PermissionMode::AcceptEdits | PermissionMode::Auto => "agent",
    }
}

/// Maps [`ModelChoice::model`](kas_domain::ModelChoice) onto the Cursor ACP `model` config value.
#[must_use]
pub(crate) fn cursor_model_config_value(model: &ModelId) -> String {
    let value = model.as_str();
    if value.is_empty() || value == "auto" || value == "default" {
        "default[]".to_owned()
    } else {
        value.to_owned()
    }
}

/// Default headless argv for `cursor-agent` (`-p` stream-json).
#[must_use]
pub(crate) fn cursor_headless_args() -> Vec<String> {
    vec![
        "-p".to_owned(),
        "--trust".to_owned(),
        "--output-format".to_owned(),
        "stream-json".to_owned(),
    ]
}

/// Locates `cursor-agent` without spawning a session.
#[must_use]
pub fn resolve_cursor_agent_binary() -> Option<PathBuf> {
    resolve_env_override(OVERRIDE_ENV).or_else(|| find_on_path(BINARY_NAME))
}

/// Health check for the Cursor profile: binary presence, optional version, gated login.
///
/// Login runs only when [`crate::LIVE_PROVIDER_CHECK_ENV`] is `1`.
#[must_use]
pub(crate) async fn check_cursor(
    provider: &ProviderId,
    binary: &Path,
    chosen: Option<&Path>,
) -> kas_app::ProviderHealth {
    let existing = resolve_binary(binary, BINARY_NAME).or_else(resolve_cursor_agent_binary);
    let Some(resolved) = crate::setup::resolve_chosen_or_existing(chosen, existing) else {
        return missing_binary_health(
            provider.clone(),
            format!("`{BINARY_NAME}` not found on PATH"),
            "install Cursor CLI so `cursor-agent` is on PATH, then run `cursor-agent login`"
                .to_owned(),
        );
    };
    let version = probe_version(&resolved);
    let (logged_in, problems, fix_hint) = if live_provider_check_allowed() {
        finish_login_probe(
            probe_cursor_login(&resolved).await,
            "cursor-agent reports not authenticated",
            "run `cursor-agent login` then check again",
            "run `cursor-agent status` / `cursor-agent login`",
        )
    } else {
        skip_live_login()
    };
    installed_health(provider.clone(), version, logged_in, problems, fix_hint)
}

async fn probe_cursor_login(binary: &Path) -> Result<bool, String> {
    let binary = binary.to_path_buf();
    let result = tokio::task::spawn_blocking(move || {
        Command::new(&binary)
            .args(["status", "--format", "json"])
            .output()
    })
    .await
    .map_err(|err| format!("status join failed: {err}"))?
    .map_err(|err| format!("failed to run `cursor-agent status`: {err}"))?;
    let stdout = String::from_utf8_lossy(&result.stdout);
    let stderr = String::from_utf8_lossy(&result.stderr);
    let combined = format!("{stdout}\n{stderr}");
    parse_cursor_logged_in(&combined).ok_or_else(|| {
        format!(
            "could not parse login from `cursor-agent status` (exit {:?})",
            result.status.code()
        )
    })
}

/// Login and account fields from `cursor-agent status --format json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CursorAuth {
    /// Whether the CLI reports an authenticated session.
    pub logged_in: bool,
    /// `userInfo.email`, when present.
    pub email: Option<String>,
}

/// Parses login from `cursor-agent status --format json` (or text fallback).
pub(crate) fn parse_cursor_auth(text: &str) -> Option<CursorAuth> {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(text.trim()) {
        let logged_in = value
            .get("isAuthenticated")
            .and_then(serde_json::Value::as_bool)
            .or_else(|| {
                value
                    .get("status")
                    .and_then(serde_json::Value::as_str)
                    .map(|status| status.eq_ignore_ascii_case("authenticated"))
            });
        if let Some(logged_in) = logged_in {
            let email = value
                .get("userInfo")
                .and_then(|info| info.get("email"))
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned);
            return Some(CursorAuth { logged_in, email });
        }
    }
    let lower = text.to_ascii_lowercase();
    if lower.contains("authenticated") && !lower.contains("unauthenticated") {
        return Some(CursorAuth {
            logged_in: true,
            email: None,
        });
    }
    if lower.contains("not logged") || lower.contains("unauthenticated") {
        return Some(CursorAuth {
            logged_in: false,
            email: None,
        });
    }
    None
}

fn parse_cursor_logged_in(text: &str) -> Option<bool> {
    parse_cursor_auth(text).map(|auth| auth.logged_in)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_permission_modes() {
        assert_eq!(cursor_mode_config_value(PermissionMode::Manual), "ask");
        assert_eq!(
            cursor_mode_config_value(PermissionMode::AcceptEdits),
            "agent"
        );
        assert_eq!(cursor_mode_config_value(PermissionMode::Auto), "agent");
    }

    #[test]
    fn maps_model_id() {
        let model = ModelId::new("default").expect("model");
        assert_eq!(cursor_model_config_value(&model), "default[]");
        let explicit = ModelId::new("default[]").expect("model");
        assert_eq!(cursor_model_config_value(&explicit), "default[]");
    }

    #[test]
    fn parses_status_json() {
        assert_eq!(
            parse_cursor_logged_in(r#"{"status":"authenticated","isAuthenticated":true}"#),
            Some(true)
        );
        assert_eq!(
            parse_cursor_logged_in(r#"{"isAuthenticated":false}"#),
            Some(false)
        );
        let auth = parse_cursor_auth(include_str!(
            "../../tests/fixtures/setup/cursor_status_authenticated.json"
        ))
        .expect("fixture");
        assert!(auth.logged_in);
        assert_eq!(auth.email.as_deref(), Some("user@example.com"));
        let logged_out = parse_cursor_auth(include_str!(
            "../../tests/fixtures/setup/cursor_status_logged_out.json"
        ))
        .expect("fixture");
        assert!(!logged_out.logged_in);
        assert!(parse_cursor_auth("not-json{{").is_none());
    }

    #[test]
    fn profile_carries_acp_and_headless_data() {
        let profile = ProviderProfile::cursor().expect("cursor");
        assert_eq!(profile.provider().as_str(), "cursor");
        assert_eq!(profile.args(), &["acp".to_owned()]);
        assert!(profile.acp_available());
        assert!(!profile.uses_headless());
        assert_eq!(profile.headless_args(), cursor_headless_args().as_slice());
        let check = profile.status_check().expect("status check");
        assert_eq!(
            check.args(),
            &[
                "status".to_owned(),
                "--format".to_owned(),
                "json".to_owned()
            ]
        );
        profile.assert_mcp_load_capabilities();
        assert_eq!(profile.skills_dir(), None);
        assert_eq!(
            profile.capabilities().env_deny(),
            Some(kas_app::EnvDenyStyle::CursorIgnore)
        );
    }
}
