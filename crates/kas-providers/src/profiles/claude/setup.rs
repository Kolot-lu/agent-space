//! Detect / auth / health wiring for the Claude profile.

use super::{BINARY_NAME, CLAUDE_CODE_EXECUTABLE_ENV, resolve_claude_acp_binary};
use crate::profile::{AuthParseResult, LaunchEnvKind, ProviderSetupSpec};
use crate::profiles::health::{
    HealthFuture, SharedSpawner, health_for_resolved_binary, installed_health,
    missing_binary_health, probe_cli_logged_in,
};
use crate::profiles::path_util::resolve_binary;
use crate::setup::{SearchRoots, find_provider_cli};
use kas_domain::ProviderId;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Setup / detect / auth data for Claude Code (fn pointers live here, not in setup/).
pub(crate) const CLAUDE_SETUP: ProviderSetupSpec = ProviderSetupSpec {
    detect_cli: "claude",
    detect_desktop_bundle: true,
    // Launch prep injects the `claude` CLI as CLAUDE_CODE_EXECUTABLE; ACP adapter uses KAS_CLAUDE_ACP.
    path_override_env: None,
    launch: LaunchEnvKind::CliPathEnv {
        cli_path_env: CLAUDE_CODE_EXECUTABLE_ENV,
        api_key_env: Some("ANTHROPIC_API_KEY"),
    },
    auth_parse: parse_claude_auth_status,
    status_argv: &["auth", "status"],
    status_fix_label: "claude auth status",
    login_argv: &["auth", "login", "--claudeai"],
    logout_argv: &["auth", "logout"],
    login_env: &[],
    login_url_wait: Duration::from_secs(15),
    login_no_url_template: Some(
        "Claude login did not print a browser URL. Run `{binary} auth login` in a terminal to sign in.",
    ),
    sign_in_hosts: &["claude.ai", "console.anthropic.com"],
    sign_in_subdomains: &["anthropic.com"],
    missing_binary_hint: "run `kas provider install claude` to download the adapter KAS needs, and ensure `claude` is logged in",
    health_check: Some(health_check_claude),
    kas_adapter: true,
};

fn health_check_claude(
    provider: ProviderId,
    binary: PathBuf,
    chosen: Option<PathBuf>,
    spawner: SharedSpawner,
) -> HealthFuture {
    Box::pin(
        async move { check_claude(spawner.as_ref(), &provider, &binary, chosen.as_deref()).await },
    )
}

fn parse_claude_auth_status(text: &str) -> Option<AuthParseResult> {
    parse_claude_auth(text).map(|auth| AuthParseResult {
        logged_in: auth.logged_in,
        email: auth.email,
        plan: auth.plan,
    })
}

/// Health check for the Claude profile: adapter presence, optional version, gated login.
///
/// `binary` is the path (or bare name) stored on the profile. Existence is checked without
/// spawning the Claude CLI; login runs only when live checks are allowed.
#[must_use]
pub(crate) async fn check_claude(
    spawner: &dyn kas_app::ProcessSpawner,
    provider: &ProviderId,
    binary: &Path,
    chosen: Option<&Path>,
) -> kas_app::ProviderHealth {
    // The same search a launch does, so a CLI outside `PATH` counts here too.
    let found = find_provider_cli(provider, &SearchRoots::host());
    let cli = crate::setup::resolve_chosen_or_existing(chosen, found);
    // Without Claude Code this is "not installed", whether or not an adapter is around.
    let Some(cli) = cli else {
        return missing_binary_health(
            provider.clone(),
            "`claude` not found".to_owned(),
            "install Claude Code and sign in with `claude`".to_owned(),
        );
    };
    let resolved = resolve_binary(binary, BINARY_NAME).or_else(resolve_claude_acp_binary);
    let Some(adapter) = resolved else {
        return installed_health(
            provider.clone(),
            None,
            None,
            vec![format!("`{BINARY_NAME}` not found")],
            Some(CLAUDE_SETUP.missing_binary_hint.to_owned()),
        );
    };
    health_for_resolved_binary(
        spawner,
        provider.clone(),
        adapter,
        || async move {
            probe_cli_logged_in(
                spawner,
                provider,
                cli,
                &["auth", "status"],
                "claude auth status",
                parse_logged_in,
            )
            .await
        },
        "claude CLI reports not logged in",
        "run `claude login` then check again",
        "run `claude auth status` / `claude login`",
    )
    .await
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

    #[test]
    fn parses_logged_in_json() {
        assert_eq!(parse_logged_in(r#"{"loggedIn": true}"#), Some(true));
        assert_eq!(parse_logged_in("loggedIn: false"), Some(false));
        let auth = parse_claude_auth(include_str!(
            "../../../tests/fixtures/setup/claude_auth_logged_in.json"
        ))
        .expect("fixture");
        assert!(auth.logged_in);
        assert_eq!(auth.email.as_deref(), Some("user@example.com"));
        assert_eq!(auth.plan.as_deref(), Some("pro"));
        let logged_out = parse_claude_auth(include_str!(
            "../../../tests/fixtures/setup/claude_auth_logged_out.json"
        ))
        .expect("fixture");
        assert!(!logged_out.logged_in);
        assert!(logged_out.email.is_none());
    }
}
