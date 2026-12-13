//! Minimal CLI health checks (providers + git). Lives here until a shared `DoctorService` exists.

use crate::compose::doctor_connector;
use kas_app::{AgentConnector, DoctorReport, ProviderHealth, ToolHealth};
use kas_domain::ProviderId;
use std::path::PathBuf;
use std::process::Command;

/// Runs provider `check` for `fake` (and `claude` when registered) plus a `git` PATH probe.
///
/// # Errors
/// Returns an error when the connector cannot be built.
pub async fn run_doctor(fake_binary: Option<PathBuf>) -> anyhow::Result<DoctorReport> {
    let connector = doctor_connector(fake_binary)?;
    Ok(collect_report(&connector).await)
}

/// Collects structured provider/tool health using an already-built connector.
pub(crate) async fn collect_report(connector: &dyn AgentConnector) -> DoctorReport {
    let mut providers = Vec::new();

    if let Ok(fake_id) = ProviderId::new("fake") {
        providers.push(connector.check(&fake_id).await);
    }
    if let Ok(claude_id) = ProviderId::new("claude") {
        providers.push(connector.check(&claude_id).await);
    }

    let tools = vec![match check_git() {
        Ok(version) => ToolHealth {
            name: "git".into(),
            installed: true,
            version: Some(version),
            fix_hint: None,
        },
        Err(message) => ToolHealth {
            name: "git".into(),
            installed: false,
            version: None,
            fix_hint: Some(message),
        },
    }];

    DoctorReport { providers, tools }
}

/// Formats a report into CLI lines and an overall success flag (fake + git must be healthy;
/// claude problems are informational only).
#[must_use]
pub fn format_report(report: &DoctorReport) -> (Vec<String>, bool) {
    let mut lines = Vec::new();
    let mut ok = true;

    for health in &report.providers {
        lines.push(format_health(health));
        if health.provider.as_str() == "fake" && (!health.installed || !health.problems.is_empty())
        {
            ok = false;
        }
    }

    for tool in &report.tools {
        if tool.installed {
            let version = tool.version.as_deref().unwrap_or("unknown");
            lines.push(format!("{}: ok ({version})", tool.name));
        } else {
            let hint = tool.fix_hint.as_deref().unwrap_or("not available");
            lines.push(format!("{}: FAIL ({hint})", tool.name));
            if tool.name == "git" {
                ok = false;
            }
        }
    }

    (lines, ok)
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
