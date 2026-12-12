//! Minimal CLI health checks (providers + git). Lives here until a shared `DoctorService` exists.

use crate::compose::doctor_connector;
use as_app::{AgentConnector, ProviderHealth};
use as_domain::ProviderId;
use std::path::PathBuf;
use std::process::Command;

/// Result of running doctor checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorReport {
    /// Human-readable lines for stdout.
    pub lines: Vec<String>,
    /// Whether the process should exit successfully.
    pub ok: bool,
}

/// Runs provider `check` for `fake` (and `claude` when registered) plus a `git` PATH probe.
///
/// # Errors
/// Returns an error when the connector cannot be built.
pub async fn run_doctor(fake_binary: Option<PathBuf>) -> anyhow::Result<DoctorReport> {
    let connector = doctor_connector(fake_binary)?;
    let mut lines = Vec::new();
    let mut ok = true;

    let fake_id = ProviderId::new("fake").map_err(|err| anyhow::anyhow!("{err}"))?;
    let fake = connector.check(&fake_id).await;
    lines.push(format_health(&fake));
    if !fake.installed || !fake.problems.is_empty() {
        ok = false;
    }

    let claude_id = ProviderId::new("claude").map_err(|err| anyhow::anyhow!("{err}"))?;
    let claude = connector.check(&claude_id).await;
    lines.push(format_health(&claude));
    // Claude is optional for P2; problems are reported but not fatal.

    match check_git() {
        Ok(version) => lines.push(format!("git: ok ({version})")),
        Err(message) => {
            lines.push(format!("git: FAIL ({message})"));
            ok = false;
        }
    }

    Ok(DoctorReport { lines, ok })
}

fn format_health(health: &ProviderHealth) -> String {
    let status = if health.installed && health.problems.is_empty() {
        "ok"
    } else {
        "FAIL"
    };
    let mut parts = vec![format!("provider {}: {status}", health.provider)];
    if let Some(version) = &health.version {
        parts.push(format!("version={version}"));
    }
    if let Some(logged_in) = health.logged_in {
        parts.push(format!("logged_in={logged_in}"));
    }
    if !health.problems.is_empty() {
        parts.push(format!("problems={}", health.problems.join("; ")));
    }
    if let Some(hint) = &health.fix_hint {
        parts.push(format!("hint={hint}"));
    }
    parts.join(", ")
}

fn check_git() -> Result<String, String> {
    let output = Command::new("git")
        .arg("--version")
        .output()
        .map_err(|err| format!("not on PATH: {err}"))?;
    if !output.status.success() {
        return Err("git --version failed".to_owned());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text.trim().to_owned())
}
