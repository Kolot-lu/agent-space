//! Detect / auth / health wiring for the Cursor profile.

use super::{BINARY_NAME, OVERRIDE_ENV, resolve_cursor_agent_binary};
use crate::profile::{AuthParseResult, LaunchEnvKind, ProviderSetupSpec};
use crate::profiles::health::{
    CliBinaryHealthParts, HealthFuture, SharedSpawner, health_for_cli_binary,
};
use kas_domain::ProviderId;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Setup / detect / auth data for Cursor Agent (fn pointers live here, not in setup/).
pub(crate) const CURSOR_SETUP: ProviderSetupSpec = ProviderSetupSpec {
    detect_cli: BINARY_NAME,
    detect_desktop_bundle: false,
    path_override_env: Some(OVERRIDE_ENV),
    launch: LaunchEnvKind::BinaryOverride {
        api_key_env: Some("CURSOR_API_KEY"),
    },
    auth_parse: parse_cursor_auth_status,
    status_argv: &["status", "--format", "json"],
    status_fix_label: "cursor-agent status --format json",
    login_argv: &["login"],
    logout_argv: &["logout"],
    login_env: &[("NO_OPEN_BROWSER", "1")],
    login_url_wait: Duration::from_secs(15),
    login_no_url_template: None,
    sign_in_hosts: &["cursor.com"],
    sign_in_subdomains: &["cursor.com"],
    missing_binary_hint: "install Cursor CLI so `cursor-agent` is on PATH, then run `cursor-agent login`",
    health_check: Some(health_check_cursor),
    kas_adapter: false,
};

fn health_check_cursor(
    provider: ProviderId,
    binary: PathBuf,
    chosen: Option<PathBuf>,
    spawner: SharedSpawner,
) -> HealthFuture {
    Box::pin(
        async move { check_cursor(spawner.as_ref(), &provider, &binary, chosen.as_deref()).await },
    )
}

fn parse_cursor_auth_status(text: &str) -> Option<AuthParseResult> {
    parse_cursor_auth(text).map(|auth| AuthParseResult {
        logged_in: auth.logged_in,
        email: auth.email,
        plan: None,
    })
}

/// Health check for the Cursor profile: binary presence, optional version, gated login.
///
/// Login runs only when [`crate::LIVE_PROVIDER_CHECK_ENV`] is `1`.
#[must_use]
pub(crate) async fn check_cursor(
    spawner: &dyn kas_app::ProcessSpawner,
    provider: &ProviderId,
    binary: &Path,
    chosen: Option<&Path>,
) -> kas_app::ProviderHealth {
    health_for_cli_binary(
        CliBinaryHealthParts {
            spawner,
            provider,
            binary,
            chosen,
            bare_name: BINARY_NAME,
            missing_hint: CURSOR_SETUP.missing_binary_hint.to_owned(),
            status_argv: &["status", "--format", "json"],
            status_label: "cursor-agent status",
            parse: parse_cursor_logged_in,
            not_logged_in_problem: "cursor-agent reports not authenticated",
            not_logged_in_hint: "run `cursor-agent login` then check again",
            probe_error_hint: "run `cursor-agent status` / `cursor-agent login`",
        },
        resolve_cursor_agent_binary,
    )
    .await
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
            "../../../tests/fixtures/setup/cursor_status_authenticated.json"
        ))
        .expect("fixture");
        assert!(auth.logged_in);
        assert_eq!(auth.email.as_deref(), Some("user@example.com"));
        let logged_out = parse_cursor_auth(include_str!(
            "../../../tests/fixtures/setup/cursor_status_logged_out.json"
        ))
        .expect("fixture");
        assert!(!logged_out.logged_in);
        assert!(parse_cursor_auth("not-json{{").is_none());
    }
}
