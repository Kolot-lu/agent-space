//! Runs the provider status commands and parses them with the profile parsers.

use super::auth::{parse_provider_auth, status_args, status_fix_command};
use crate::cli::{Caller, log_start};
use crate::known;
use crate::process::STATUS_PROBE_TIMEOUT;
use crate::profiles::probe_version;
use kas_app::{AccountLabel, AppResult, ProcessSpawner, ProcessSpec, SetupFix, SetupProblem};
use kas_domain::ProviderId;
use std::path::Path;
use std::sync::Arc;

/// Result of `binary --version` plus the provider auth-status command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ProbeReport {
    /// First line of `--version`, when it succeeded.
    pub version: Option<String>,
    /// Whether the CLI reported a subscription login.
    pub logged_in: bool,
    /// Email and plan from the status JSON, when present.
    pub account: Option<AccountLabel>,
    /// Set when the status command could not be parsed. Never includes command output.
    pub problem: Option<SetupProblem>,
}

/// Runs the provider CLI through the injected spawner (bounded, tree kill on timeout).
#[derive(Clone)]
pub(super) struct ProcessSetupProbe {
    spawner: Arc<dyn ProcessSpawner>,
}

impl ProcessSetupProbe {
    pub(super) fn new(spawner: Arc<dyn ProcessSpawner>) -> Self {
        Self { spawner }
    }

    /// Probes `binary` for version and auth status.
    ///
    /// # Errors
    /// Never fails today; a failed status command is reported in [`ProbeReport::problem`].
    pub(super) async fn probe(
        &self,
        provider: &ProviderId,
        binary: &Path,
    ) -> AppResult<ProbeReport> {
        let spawner = self.spawner.as_ref();
        let version = probe_version(spawner, binary, provider, Caller::Status).await;
        let provider_name = provider.as_str();
        log_start(provider, Caller::Status, binary, status_args(provider));
        let spec = ProcessSpec::new(binary, std::env::temp_dir())
            .args(status_args(provider).iter().copied())
            .merged_output();
        let Ok(output) = spawner.output(spec, STATUS_PROBE_TIMEOUT).await else {
            return Ok(ProbeReport {
                version,
                logged_in: false,
                account: None,
                problem: Some(SetupProblem::program_broken(
                    known::display_name(provider_name),
                    binary,
                )),
            });
        };
        Ok(report_from_status(provider, binary, version, &output.text))
    }
}

fn report_from_status(
    provider: &ProviderId,
    binary: &Path,
    version: Option<String>,
    text: &str,
) -> ProbeReport {
    let provider_name = provider.as_str();
    match parse_provider_auth(provider, text) {
        Some(auth) => ProbeReport {
            version,
            logged_in: auth.logged_in,
            account: auth.account,
            problem: None,
        },
        // Neither the version nor the status can be read: the program itself is broken.
        None if version.is_none() => ProbeReport {
            version,
            logged_in: false,
            account: None,
            problem: Some(SetupProblem::program_broken(
                known::display_name(provider_name),
                binary,
            )),
        },
        None => ProbeReport {
            version,
            logged_in: false,
            account: None,
            problem: Some(problem(
                format!("could not parse `{provider_name}` auth status"),
                status_fix_command(provider),
            )),
        },
    }
}

fn problem(message: String, fix_command: Option<String>) -> SetupProblem {
    SetupProblem {
        fix_command,
        ..SetupProblem::new(message, SetupFix::Other)
    }
}
