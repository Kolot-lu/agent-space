//! Preview/report helpers and UI requests for `kas panic`.

use crate::cli::ui_client::{UiClientError, request_once};
use kas_protocol::{Command, CommandOutput};
use std::io;
use std::net::SocketAddr;
use std::path::Path;

/// Holds the UI token inside the data dir; `kas serve` creates it, the other commands read it.
pub(crate) const UI_TOKEN_FILE: &str = "ui.token";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreviewCounts {
    pub(crate) commands: u32,
    pub(crate) agents: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReportCounts {
    pub(crate) killed_commands: u32,
    pub(crate) cancelled_commands: u32,
    pub(crate) paused_agents: usize,
    pub(crate) failures: Vec<String>,
}

/// Resolves the UI token: flag, then env, then `{data_dir}/ui.token`.
pub(crate) fn resolve_token(
    flag: Option<String>,
    env: Option<String>,
    data_dir: &Path,
) -> Result<String, String> {
    if let Some(token) = flag {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return Err("UI token from --token is empty".into());
        }
        return Ok(trimmed.to_owned());
    }
    if let Some(token) = env {
        let trimmed = token.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.to_owned());
        }
    }
    let path = data_dir.join(UI_TOKEN_FILE);
    match std::fs::read_to_string(&path) {
        Ok(contents) => {
            let trimmed = contents.trim();
            if trimmed.is_empty() {
                Err(format!("UI token file is empty: {}", path.display()))
            } else {
                Ok(trimmed.to_owned())
            }
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => Err(format!(
            "no UI token: pass --token, set KAS_UI_TOKEN, or create {}",
            path.display()
        )),
        Err(err) => Err(format!("failed to read {}: {err}", path.display())),
    }
}

/// True when the confirmation answer is `y` or `yes` (any case, trimmed).
pub(crate) fn confirms(answer: &str) -> bool {
    matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

pub(crate) fn format_preview_line(preview: &PreviewCounts) -> String {
    format!(
        "Will stop {} commands and pause {} agents. Continue? [y/N]",
        preview.commands, preview.agents
    )
}

pub(crate) fn format_report_lines(report: &ReportCounts) -> Vec<String> {
    let stopped = report
        .killed_commands
        .saturating_add(report.cancelled_commands);
    let mut lines = if stopped == 0 && report.paused_agents == 0 {
        vec!["Nothing to stop.".to_owned()]
    } else {
        vec![format!(
            "Stopped {stopped} commands ({} cancelled), paused {} agents.",
            report.cancelled_commands, report.paused_agents
        )]
    };
    for failure in &report.failures {
        lines.push(format!("Failure: {failure}"));
    }
    lines
}

pub(super) async fn request_preview(
    bind: SocketAddr,
    token: &str,
) -> Result<PreviewCounts, UiClientError> {
    match request_once(bind, token, Command::GetPanicPreview).await? {
        CommandOutput::PanicPreview {
            running_commands,
            queued_commands,
            agents,
            ..
        } => Ok(PreviewCounts {
            commands: running_commands.saturating_add(queued_commands),
            agents: agents.len(),
        }),
        other => Err(UiClientError::Protocol(format!(
            "expected panic_preview, got {other:?}"
        ))),
    }
}

pub(super) async fn request_panic(
    bind: SocketAddr,
    token: &str,
) -> Result<ReportCounts, UiClientError> {
    match request_once(bind, token, Command::Panic).await? {
        CommandOutput::PanicReport {
            killed_commands,
            cancelled_commands,
            paused_agents,
            failures,
            ..
        } => Ok(ReportCounts {
            killed_commands,
            cancelled_commands,
            paused_agents: paused_agents.len(),
            failures,
        }),
        other => Err(UiClientError::Protocol(format!(
            "expected panic_report, got {other:?}"
        ))),
    }
}
