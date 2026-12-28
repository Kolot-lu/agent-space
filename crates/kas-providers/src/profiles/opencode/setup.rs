//! Detect / auth / health wiring for the `opencode` profile.

use super::{BINARY_NAME, OVERRIDE_ENV, resolve_opencode_binary};
use crate::profile::{AuthParseResult, LaunchEnvKind, ProviderSetupSpec};
use crate::profiles::health::{
    CliBinaryHealthParts, HealthFuture, SharedSpawner, health_for_cli_binary,
};
use kas_domain::ProviderId;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Setup / detect / auth data for `opencode` (fn pointers live here, not in setup/).
pub(crate) const OPENCODE_SETUP: ProviderSetupSpec = ProviderSetupSpec {
    detect_cli: BINARY_NAME,
    detect_desktop_bundle: false,
    path_override_env: Some(OVERRIDE_ENV),
    launch: LaunchEnvKind::BinaryOverride { api_key_env: None },
    auth_parse: parse_opencode_auth_status,
    status_argv: &["auth", "list"],
    status_fix_label: "opencode auth list",
    login_argv: &["auth", "login"],
    logout_argv: &["auth", "logout"],
    login_env: &[],
    login_url_wait: Duration::from_secs(15),
    login_no_url_template: Some(
        "OpenCode login did not print a browser URL. Run `{binary} auth login` in a terminal.",
    ),
    sign_in_hosts: &["opencode.ai"],
    sign_in_subdomains: &["opencode.ai"],
    missing_binary_hint: "install OpenCode so `opencode` is on PATH (see https://opencode.ai), then run `opencode auth login`",
    health_check: Some(health_check_opencode),
    kas_adapter: false,
};

fn health_check_opencode(
    provider: ProviderId,
    binary: PathBuf,
    chosen: Option<PathBuf>,
    spawner: SharedSpawner,
) -> HealthFuture {
    Box::pin(async move {
        check_opencode(spawner.as_ref(), &provider, &binary, chosen.as_deref()).await
    })
}

fn parse_opencode_auth_status(text: &str) -> Option<AuthParseResult> {
    parse_opencode_auth(text).map(|auth| AuthParseResult {
        logged_in: auth.logged_in,
        email: None,
        plan: None,
    })
}

/// Health check for the `opencode` profile: binary presence, optional version, gated login.
#[must_use]
pub(crate) async fn check_opencode(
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
            missing_hint: OPENCODE_SETUP.missing_binary_hint.to_owned(),
            status_argv: &["auth", "list"],
            status_label: "opencode auth list",
            parse: parse_opencode_logged_in,
            not_logged_in_problem: "opencode reports no credentials",
            not_logged_in_hint: "run `opencode auth login` then check again",
            probe_error_hint: "run `opencode auth list` / `opencode auth login`",
        },
        resolve_opencode_binary,
    )
    .await
}

/// Login summary from `opencode auth list` (never from credential files).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OpenCodeAuth {
    /// Whether the CLI lists at least one credential.
    pub logged_in: bool,
}

/// Parses login from `opencode auth list` text (ANSI stripped).
pub(crate) fn parse_opencode_auth(text: &str) -> Option<OpenCodeAuth> {
    let plain = strip_ansi(text);
    let lower = plain.to_ascii_lowercase();
    if let Some(count) = credentials_count(&lower) {
        return Some(OpenCodeAuth {
            logged_in: count > 0,
        });
    }
    if lower.contains('●') || lower.contains('•') {
        return Some(OpenCodeAuth { logged_in: true });
    }
    if lower.contains("no credentials") || lower.contains("0 credentials") {
        return Some(OpenCodeAuth { logged_in: false });
    }
    None
}

fn parse_opencode_logged_in(text: &str) -> Option<bool> {
    parse_opencode_auth(text).map(|auth| auth.logged_in)
}

fn credentials_count(lower: &str) -> Option<u32> {
    let tokens: Vec<&str> = lower.split_whitespace().collect();
    for window in tokens.windows(2) {
        if window[1].starts_with("credential")
            && let Ok(n) = window[0].parse::<u32>()
        {
            return Some(n);
        }
    }
    None
}

fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for next in chars.by_ref() {
                    if next.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_auth_list_signed_in_and_out() {
        let signed_in = "\u{1b}[0m\n┌  Credentials\n│\n●  OpenCode Go api\n│\n└  1 credentials\n";
        let auth = parse_opencode_auth(signed_in).expect("signed in");
        assert!(auth.logged_in);
        let signed_out = "┌  Credentials\n│\n└  0 credentials\n";
        let out = parse_opencode_auth(signed_out).expect("signed out");
        assert!(!out.logged_in);
        assert!(parse_opencode_auth("not-a-status").is_none());
    }
}
