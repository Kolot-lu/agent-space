//! Cursor provider profile: launches `cursor-agent acp`.
//!
//! # Binary resolution
//!
//! 1. `AGENT_SPACE_CURSOR_AGENT` — absolute path override (tests / custom installs).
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
//! Cursor modes (spike S2): `agent` / `plan` / `ask`. Model values often need brackets
//! (e.g. `default[]`).

use crate::catalog::ModelCatalogEntry;
use crate::profile::{CheckCommand, ProviderProfile};
use crate::profiles::path_util::{find_on_path, probe_version, resolve_binary};
use as_app::ProviderHealth;
use as_domain::{DomainError, ModelId, PermissionMode, ProviderId, ReasoningEffort};
use std::collections::BTreeMap;
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

const BINARY_NAME: &str = "cursor-agent";
const OVERRIDE_ENV: &str = "AGENT_SPACE_CURSOR_AGENT";

impl ProviderProfile {
    /// Built-in Cursor ACP profile (`cursor-agent acp`).
    ///
    /// # Errors
    /// Returns [`DomainError`] if the `cursor` provider id fails validation (it should not).
    pub fn cursor() -> Result<Self, DomainError> {
        let binary = resolve_cursor_agent_binary().unwrap_or_else(|| PathBuf::from(BINARY_NAME));
        // Capabilities from spike S2: MCP + session/load work; terminal/create unused;
        // mid-turn steering not wired.
        Ok(Self::new(
            ProviderId::new("cursor")?,
            binary.clone(),
            vec!["acp".to_owned()],
            BTreeMap::new(),
        )
        .with_headless(
            None,
            vec![
                "-p".to_owned(),
                "--trust".to_owned(),
                "--output-format".to_owned(),
                "stream-json".to_owned(),
            ],
        )
        .with_status_check(CheckCommand::new(
            binary,
            vec![
                "status".to_owned(),
                "--format".to_owned(),
                "json".to_owned(),
            ],
        ))
        .with_login_fix_hint("run `cursor-agent login` then retry Doctor")
        .with_supports_mcp(true)
        .with_supports_load(true)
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

/// Maps [`ModelChoice::model`](as_domain::ModelChoice) onto the Cursor ACP `model` config value.
#[must_use]
pub(crate) fn cursor_model_config_value(model: &ModelId) -> String {
    let value = model.as_str();
    if value.is_empty() || value == "auto" || value == "default" {
        "default[]".to_owned()
    } else {
        value.to_owned()
    }
}

/// Locates `cursor-agent` without spawning a session.
#[must_use]
pub fn resolve_cursor_agent_binary() -> Option<PathBuf> {
    if let Ok(override_path) = env::var(OVERRIDE_ENV) {
        let path = PathBuf::from(override_path);
        if path.is_file() {
            return Some(path);
        }
    }
    find_on_path(BINARY_NAME)
}

/// Health check for the Cursor profile: binary presence, optional version, gated login.
///
/// Login runs only when [`crate::LIVE_PROVIDER_CHECK_ENV`] is `1`.
#[must_use]
pub(crate) async fn check_cursor(provider: &ProviderId, binary: &Path) -> ProviderHealth {
    let Some(resolved) = resolve_binary(binary, BINARY_NAME).or_else(resolve_cursor_agent_binary)
    else {
        return ProviderHealth {
            provider: provider.clone(),
            installed: false,
            version: None,
            logged_in: None,
            problems: vec![format!(
                "`{BINARY_NAME}` not found on PATH or `{OVERRIDE_ENV}`"
            )],
            fix_hint: Some(
                "install Cursor CLI so `cursor-agent` is on PATH, then run `cursor-agent login`"
                    .to_owned(),
            ),
        };
    };
    let version = probe_version(&resolved);
    let mut problems = Vec::new();
    let mut fix_hint = None;
    let logged_in = if live_check_allowed() {
        match probe_cursor_login(&resolved).await {
            Ok(logged_in) => {
                if !logged_in {
                    problems.push("cursor-agent reports not authenticated".to_owned());
                    fix_hint = Some("run `cursor-agent login` then retry Doctor".to_owned());
                }
                Some(logged_in)
            }
            Err(message) => {
                problems.push(message);
                fix_hint = Some("run `cursor-agent status` / `cursor-agent login`".to_owned());
                None
            }
        }
    } else {
        problems.push(format!(
            "live login check skipped (set `{}=1` to run `cursor-agent status`)",
            crate::LIVE_PROVIDER_CHECK_ENV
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
    matches!(env::var(crate::LIVE_PROVIDER_CHECK_ENV).as_deref(), Ok("1"))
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

/// Parses login from `cursor-agent status --format json` (or text fallback).
fn parse_cursor_logged_in(text: &str) -> Option<bool> {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(text.trim()) {
        if let Some(flag) = value
            .get("isAuthenticated")
            .and_then(serde_json::Value::as_bool)
        {
            return Some(flag);
        }
        if let Some(status) = value.get("status").and_then(serde_json::Value::as_str) {
            return Some(status.eq_ignore_ascii_case("authenticated"));
        }
    }
    let lower = text.to_ascii_lowercase();
    if lower.contains("authenticated") && !lower.contains("unauthenticated") {
        return Some(true);
    }
    if lower.contains("not logged") || lower.contains("unauthenticated") {
        return Some(false);
    }
    None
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
    }

    #[test]
    fn profile_carries_acp_and_headless_data() {
        let profile = ProviderProfile::cursor().expect("cursor");
        assert_eq!(profile.provider().as_str(), "cursor");
        assert_eq!(profile.args(), &["acp".to_owned()]);
        assert!(profile.acp_available());
        assert!(!profile.uses_headless());
        assert!(
            profile
                .headless_args()
                .iter()
                .any(|arg| arg == "--output-format")
        );
        let check = profile.status_check().expect("status check");
        assert_eq!(
            check.args(),
            &[
                "status".to_owned(),
                "--format".to_owned(),
                "json".to_owned()
            ]
        );
        assert!(profile.supports_mcp());
        assert!(profile.supports_load());
        assert!(!profile.supports_terminal());
        assert!(!profile.supports_steering());
    }
}
