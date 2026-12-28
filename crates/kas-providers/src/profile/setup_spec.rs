//! Setup / detect / launch / auth data carried on a provider profile.

use futures::future::BoxFuture;
use kas_app::{ProcessSpawner, ProviderHealth};
use kas_domain::ProviderId;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// Parsed CLI auth-status fields. Callers must not log the email.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthParseResult {
    /// Whether the CLI reports a logged-in subscription / credentials.
    pub logged_in: bool,
    /// Account email, when present.
    pub email: Option<String>,
    /// Plan / tier label, when present.
    pub plan: Option<String>,
}

/// Parses Doctor / setup auth-status stdout for one provider.
pub type AuthParseFn = fn(&str) -> Option<AuthParseResult>;

/// Runs the Doctor health / login probe for one provider (owned paths for `'static` futures).
///
/// Arguments: provider, profile binary, user-chosen binary, and the spawner for probes.
pub type HealthCheckFn = fn(
    ProviderId,
    PathBuf,
    Option<PathBuf>,
    Arc<dyn ProcessSpawner>,
) -> BoxFuture<'static, ProviderHealth>;

/// How [`crate::ProviderLaunchPrep`] injects the resolved CLI and API key.
///
/// Generic strategies — not per-provider names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchEnvKind {
    /// Keep the profile binary; set `cli_path_env` to the resolved CLI path (+ optional API key).
    CliPathEnv {
        /// Env var that receives the resolved CLI absolute path (e.g. `CLAUDE_CODE_EXECUTABLE`).
        cli_path_env: &'static str,
        /// Env var for a stored API key, when the provider accepts one.
        api_key_env: Option<&'static str>,
    },
    /// Override the launch binary; optionally set `api_key_env` from the secret store.
    BinaryOverride {
        /// Env var for a stored API key, when the provider accepts one.
        api_key_env: Option<&'static str>,
    },
}

/// Data-driven setup wiring so callers do not `match` on provider name strings.
///
/// Auth parsing and health probes are function pointers defined in the provider's profile
/// module; adding a provider updates that module and the `specs` table only.
#[derive(Clone)]
pub struct ProviderSetupSpec {
    /// CLI file name searched on PATH / under home (no directory).
    pub detect_cli: &'static str,
    /// Whether to also look for a desktop app bundle under home.
    pub detect_desktop_bundle: bool,
    /// Absolute-path override env (e.g. `KAS_CURSOR_AGENT`), when set.
    pub path_override_env: Option<&'static str>,
    /// Launch prep strategy.
    pub launch: LaunchEnvKind,
    /// Parses auth-status CLI output; defined in the profile module.
    pub auth_parse: AuthParseFn,
    /// Argv after the binary for the status / login probe.
    pub status_argv: &'static [&'static str],
    /// Human-readable status command for fix hints.
    pub status_fix_label: &'static str,
    /// Argv for interactive / URL login.
    pub login_argv: &'static [&'static str],
    /// Argv for logout.
    pub logout_argv: &'static [&'static str],
    /// Extra env for the login child.
    pub login_env: &'static [(&'static str, &'static str)],
    /// Max wait for a login URL on stdout/stderr.
    pub login_url_wait: Duration,
    /// Message when no URL appears; `{binary}` is replaced with the CLI path.
    pub login_no_url_template: Option<&'static str>,
    /// Exact https hosts allowed for sign-in URLs.
    pub sign_in_hosts: &'static [&'static str],
    /// Apex domains whose subdomains are also allowed.
    pub sign_in_subdomains: &'static [&'static str],
    /// Doctor hint when the binary is missing (install text; not an installer).
    pub missing_binary_hint: &'static str,
    /// Doctor health probe; `None` means installed-with-no-login-probe.
    pub health_check: Option<HealthCheckFn>,
    /// The session runs an adapter that KAS can download, not the detected CLI itself.
    pub kas_adapter: bool,
}

impl std::fmt::Debug for ProviderSetupSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderSetupSpec")
            .field("detect_cli", &self.detect_cli)
            .field("launch", &self.launch)
            .field("status_argv", &self.status_argv)
            .field("has_health_check", &self.health_check.is_some())
            .finish_non_exhaustive()
    }
}

impl PartialEq for ProviderSetupSpec {
    fn eq(&self, other: &Self) -> bool {
        self.detect_cli == other.detect_cli
            && self.detect_desktop_bundle == other.detect_desktop_bundle
            && self.path_override_env == other.path_override_env
            && self.launch == other.launch
            && self.status_argv == other.status_argv
            && self.status_fix_label == other.status_fix_label
            && self.login_argv == other.login_argv
            && self.logout_argv == other.logout_argv
            && self.login_env == other.login_env
            && self.login_url_wait == other.login_url_wait
            && self.login_no_url_template == other.login_no_url_template
            && self.sign_in_hosts == other.sign_in_hosts
            && self.sign_in_subdomains == other.sign_in_subdomains
            && self.missing_binary_hint == other.missing_binary_hint
            && self.kas_adapter == other.kas_adapter
            && self.auth_parse as usize == other.auth_parse as usize
            && self.health_check.map(|f| f as usize) == other.health_check.map(|f| f as usize)
    }
}

impl Eq for ProviderSetupSpec {}
