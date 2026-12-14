//! Runs the provider status commands and parses them with the profile parsers.

use super::auth::{parse_provider_auth, status_args, status_fix_command};
use crate::profiles::probe_version;
use kas_app::{AccountLabel, AppResult, SetupProblem};
use kas_domain::ProviderId;
use std::path::Path;
use std::process::Command;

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

/// Spawns the provider CLI. Not used from tests.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct ProcessSetupProbe;

impl ProcessSetupProbe {
    /// Probes `binary` for version and auth status.
    ///
    /// # Errors
    /// Returns [`kas_app::AppError::Runtime`] when the blocking task cannot be joined.
    pub(super) async fn probe(
        &self,
        provider: &ProviderId,
        binary: &Path,
    ) -> AppResult<ProbeReport> {
        let binary = binary.to_path_buf();
        let provider_name = provider.as_str().to_owned();
        let provider_id = provider.clone();
        tokio::task::spawn_blocking(move || probe_blocking(&provider_id, &binary, &provider_name))
            .await
            .map_err(|err| kas_app::AppError::Runtime(format!("provider probe join failed: {err}")))
    }
}

fn probe_blocking(provider: &ProviderId, binary: &Path, provider_name: &str) -> ProbeReport {
    let version = probe_version(binary);
    let output = Command::new(binary).args(status_args(provider)).output();
    let Ok(output) = output else {
        return ProbeReport {
            version,
            logged_in: false,
            account: None,
            problem: Some(problem(
                format!("could not run `{provider_name}` status"),
                status_fix_command(provider),
            )),
        };
    };
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    match parse_provider_auth(provider, &text) {
        Some(auth) => ProbeReport {
            version,
            logged_in: auth.logged_in,
            account: auth.account,
            problem: None,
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
        message,
        fix_command,
    }
}
