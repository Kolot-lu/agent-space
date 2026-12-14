//! Shared [`ProviderHealth`] builders for profile doctor checks.

use kas_app::ProviderHealth;
use kas_domain::ProviderId;
use std::env;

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
