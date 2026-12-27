//! Shared [`ProviderHealth`] builders for profile doctor checks.

use crate::cli::{Caller, log_start};
use crate::process::STATUS_PROBE_TIMEOUT;
use crate::profiles::path_util::resolve_binary;
use kas_app::{ProcessSpawner, ProcessSpec, ProviderHealth};
use kas_domain::ProviderId;
use std::env;
use std::path::{Path, PathBuf};

/// Boxed future a profile's `HealthCheckFn` returns.
pub(crate) type HealthFuture = futures::future::BoxFuture<'static, ProviderHealth>;
/// Spawner handle a profile's `HealthCheckFn` receives for its probes.
pub(crate) type SharedSpawner = std::sync::Arc<dyn ProcessSpawner>;

/// Env gate for live `claude auth status` / `cursor-agent status` during doctor checks.
///
/// Unit/integration tests must leave this unset so CI never talks to real CLIs.
pub const LIVE_PROVIDER_CHECK_ENV: &str = "KAS_ALLOW_LIVE_PROVIDER_CHECK";

/// Whether live login probes (`claude auth status` / `cursor-agent status`) may run.
#[must_use]
pub(crate) fn live_provider_check_allowed() -> bool {
    matches!(env::var(LIVE_PROVIDER_CHECK_ENV).as_deref(), Ok("1"))
}

/// Health when the provider binary could not be resolved.
#[must_use]
pub(crate) fn missing_binary_health(
    provider: ProviderId,
    problem: String,
    fix_hint: String,
) -> ProviderHealth {
    ProviderHealth {
        provider,
        installed: false,
        version: None,
        logged_in: None,
        problems: vec![problem],
        fix_hint: Some(fix_hint),
    }
}

/// Health when the binary is present (version / login may still be incomplete).
#[must_use]
pub(crate) fn installed_health(
    provider: ProviderId,
    version: Option<String>,
    logged_in: Option<bool>,
    problems: Vec<String>,
    fix_hint: Option<String>,
) -> ProviderHealth {
    ProviderHealth {
        provider,
        installed: true,
        version,
        logged_in,
        problems,
        fix_hint,
    }
}

/// Maps a live login probe into `(logged_in, problems, fix_hint)`.
#[must_use]
pub(crate) fn finish_login_probe(
    result: Result<bool, String>,
    not_logged_in_problem: &str,
    not_logged_in_hint: &str,
    probe_error_hint: &str,
) -> (Option<bool>, Vec<String>, Option<String>) {
    match result {
        Ok(logged_in) => {
            if logged_in {
                (Some(true), Vec::new(), None)
            } else {
                (
                    Some(false),
                    vec![not_logged_in_problem.to_owned()],
                    Some(not_logged_in_hint.to_owned()),
                )
            }
        }
        Err(message) => (None, vec![message], Some(probe_error_hint.to_owned())),
    }
}

/// Skip live login when [`live_provider_check_allowed`] is false.
///
/// Returns `logged_in: None` with no user-facing problems or hints.
#[must_use]
pub(crate) fn skip_live_login() -> (Option<bool>, Vec<String>, Option<String>) {
    (None, Vec::new(), None)
}

/// Runs `binary` with `args` (stdout and stderr merged, bounded) and parses login.
pub(crate) async fn probe_cli_logged_in(
    spawner: &dyn ProcessSpawner,
    provider: &ProviderId,
    binary: PathBuf,
    args: &'static [&'static str],
    command_label: &str,
    parse: fn(&str) -> Option<bool>,
) -> Result<bool, String> {
    log_start(provider, Caller::Health, &binary, args);
    let spec = ProcessSpec::new(binary, env::temp_dir())
        .args(args.iter().copied())
        .merged_output();
    let result = spawner
        .output(spec, STATUS_PROBE_TIMEOUT)
        .await
        .map_err(|err| format!("failed to run `{command_label}`: {err}"))?;
    parse(&result.text).ok_or_else(|| {
        format!(
            "could not parse login from `{command_label}` (exit {})",
            result.exit_code
        )
    })
}

/// Version + gated live login probe once the binary path is known.
pub(crate) async fn health_for_resolved_binary<F, Fut>(
    spawner: &dyn ProcessSpawner,
    provider: ProviderId,
    resolved: PathBuf,
    login: F,
    not_logged_in_problem: &str,
    not_logged_in_hint: &str,
    probe_error_hint: &str,
) -> ProviderHealth
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<bool, String>>,
{
    let version =
        crate::profiles::path_util::probe_version(spawner, &resolved, &provider, Caller::Health)
            .await;
    let (logged_in, problems, fix_hint) = if live_provider_check_allowed() {
        finish_login_probe(
            login().await,
            not_logged_in_problem,
            not_logged_in_hint,
            probe_error_hint,
        )
    } else {
        skip_live_login()
    };
    installed_health(provider, version, logged_in, problems, fix_hint)
}

/// Inputs for [`health_for_cli_binary`] after the binary path is known.
pub(crate) struct CliBinaryHealthParts<'a> {
    pub spawner: &'a dyn ProcessSpawner,
    pub provider: &'a ProviderId,
    pub binary: &'a Path,
    pub chosen: Option<&'a Path>,
    pub bare_name: &'static str,
    pub missing_hint: String,
    pub status_argv: &'static [&'static str],
    pub status_label: &'static str,
    pub parse: fn(&str) -> Option<bool>,
    pub not_logged_in_problem: &'static str,
    pub not_logged_in_hint: &'static str,
    pub probe_error_hint: &'static str,
}

/// Resolve profile binary → missing hint, else version + gated status probe.
pub(crate) async fn health_for_cli_binary(
    parts: CliBinaryHealthParts<'_>,
    resolve_fallback: impl FnOnce() -> Option<PathBuf>,
) -> ProviderHealth {
    let existing = resolve_binary(parts.binary, parts.bare_name).or_else(resolve_fallback);
    let Some(resolved) = crate::setup::resolve_chosen_or_existing(parts.chosen, existing) else {
        return missing_binary_health(
            parts.provider.clone(),
            format!("`{}` not found on PATH", parts.bare_name),
            parts.missing_hint,
        );
    };
    let resolved_for_probe = resolved.clone();
    let status_argv = parts.status_argv;
    let status_label = parts.status_label;
    let parse = parts.parse;
    let spawner = parts.spawner;
    health_for_resolved_binary(
        spawner,
        parts.provider.clone(),
        resolved,
        move || {
            probe_cli_logged_in(
                spawner,
                parts.provider,
                resolved_for_probe,
                status_argv,
                status_label,
                parse,
            )
        },
        parts.not_logged_in_problem,
        parts.not_logged_in_hint,
        parts.probe_error_hint,
    )
    .await
}
