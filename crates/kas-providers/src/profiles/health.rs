//! Shared [`ProviderHealth`] builders for profile doctor checks.

use crate::profiles::path_util::resolve_binary;
use kas_app::ProviderHealth;
use kas_domain::ProviderId;
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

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

/// Joins CLI stdout/stderr for auth / status parsers.
#[must_use]
pub(crate) fn combined_stdio(stdout: &[u8], stderr: &[u8]) -> String {
    format!(
        "{}\n{}",
        String::from_utf8_lossy(stdout),
        String::from_utf8_lossy(stderr)
    )
}

/// Runs `binary` with `args` on a blocking thread and parses login from combined stdio.
pub(crate) async fn probe_cli_logged_in(
    binary: PathBuf,
    args: &'static [&'static str],
    command_label: &str,
    parse: fn(&str) -> Option<bool>,
) -> Result<bool, String> {
    let owned_args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let result =
        tokio::task::spawn_blocking(move || Command::new(&binary).args(&owned_args).output())
            .await
            .map_err(|err| format!("{command_label} join failed: {err}"))?
            .map_err(|err| format!("failed to run `{command_label}`: {err}"))?;
    let combined = combined_stdio(&result.stdout, &result.stderr);
    parse(&combined).ok_or_else(|| {
        format!(
            "could not parse login from `{command_label}` (exit {:?})",
            result.status.code()
        )
    })
}

/// Version + gated live login probe once the binary path is known.
pub(crate) async fn health_for_resolved_binary<F, Fut>(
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
    let version = crate::profiles::path_util::probe_version(&resolved);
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
    health_for_resolved_binary(
        parts.provider.clone(),
        resolved,
        move || probe_cli_logged_in(resolved_for_probe, status_argv, status_label, parse),
        parts.not_logged_in_problem,
        parts.not_logged_in_hint,
        parts.probe_error_hint,
    )
    .await
}
