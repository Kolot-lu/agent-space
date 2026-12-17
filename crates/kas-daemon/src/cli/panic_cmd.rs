//! `kas panic`: stop all agent work via the UI protocol.

use super::ui_client::{UiClientError, request_once};
use crate::config::{default_bind_addr, default_data_dir};
use kas_protocol::{Command, CommandOutput};
use std::io::{self, BufRead, IsTerminal, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// CLI arguments for [`run_panic_cli`].
#[derive(Debug, Clone)]
pub struct PanicCliArgs {
    /// Daemon bind address (`ws://{bind}/ui`).
    pub bind: SocketAddr,
    /// Explicit UI token (`--token`).
    pub token: Option<String>,
    /// Data directory that may contain `ui.token`.
    pub data_dir: Option<PathBuf>,
    /// Skip the confirmation prompt.
    pub yes: bool,
}

impl Default for PanicCliArgs {
    fn default() -> Self {
        Self {
            bind: default_bind_addr(),
            token: None,
            data_dir: None,
            yes: false,
        }
    }
}

/// Exit codes for `kas panic`.
const EXIT_OK: u8 = 0;
const EXIT_ABORTED: u8 = 1;
const EXIT_PROTOCOL: u8 = 2;
const EXIT_FAILURES: u8 = 3;

const UI_TOKEN_FILE: &str = "ui.token";

/// Runs `kas panic`, writing user-facing lines to `out`.
///
/// When `yes` is false and stdin is a terminal, asks for confirmation after a preview.
/// Non-interactive stdin skips the prompt (same as `--yes`).
pub async fn run_panic_cli(args: PanicCliArgs) -> ExitCode {
    let mut stdout = io::stdout();
    let mut stderr = io::stderr();
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let code = run_panic_cli_io(
        args,
        &mut input,
        &mut stdout,
        &mut stderr,
        io::stdin().is_terminal(),
    )
    .await;
    ExitCode::from(code)
}

/// Testable entry: same behaviour as [`run_panic_cli`] with injectable IO.
pub async fn run_panic_cli_io(
    args: PanicCliArgs,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
    stdin_is_terminal: bool,
) -> u8 {
    let data_dir = match resolve_data_dir(args.data_dir) {
        Ok(path) => path,
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            return EXIT_PROTOCOL;
        }
    };
    // `args.token` is already filled from `--token` or env `KAS_UI_TOKEN` by clap.
    let token = match resolve_token(args.token, None, &data_dir) {
        Ok(token) => token,
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            return EXIT_PROTOCOL;
        }
    };
    let skip_confirm = args.yes || !stdin_is_terminal;
    if !skip_confirm {
        match request_preview(args.bind, &token).await {
            Ok(preview) => {
                let _ = writeln!(out, "{}", format_preview_line(&preview));
                let _ = out.flush();
            }
            Err(error) => {
                let _ = writeln!(err, "error: {error}");
                return EXIT_PROTOCOL;
            }
        }
        let mut line = String::new();
        if input.read_line(&mut line).is_err() {
            let _ = writeln!(err, "error: failed to read confirmation");
            return EXIT_PROTOCOL;
        }
        if !confirms(&line) {
            let _ = writeln!(out, "Aborted.");
            return EXIT_ABORTED;
        }
    }
    match request_panic(args.bind, &token).await {
        Ok(report) => {
            for line in format_report_lines(&report) {
                let _ = writeln!(out, "{line}");
            }
            if report.failures.is_empty() {
                EXIT_OK
            } else {
                EXIT_FAILURES
            }
        }
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            EXIT_PROTOCOL
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreviewCounts {
    commands: u32,
    agents: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReportCounts {
    killed_commands: u32,
    cancelled_commands: u32,
    paused_agents: usize,
    failures: Vec<String>,
}

fn resolve_data_dir(explicit: Option<PathBuf>) -> Result<PathBuf, String> {
    match explicit {
        Some(path) => Ok(path),
        None => default_data_dir().map_err(|err| err.to_string()),
    }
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

async fn request_preview(bind: SocketAddr, token: &str) -> Result<PreviewCounts, UiClientError> {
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

async fn request_panic(bind: SocketAddr, token: &str) -> Result<ReportCounts, UiClientError> {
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

#[cfg(test)]
mod tests {
    use super::{
        PreviewCounts, ReportCounts, confirms, format_preview_line, format_report_lines,
        resolve_token,
    };
    use std::fs;
    use std::path::Path;

    #[test]
    fn token_prefers_flag_over_env_and_file() {
        let dir = tempfile::tempdir().expect("temp");
        write_token(dir.path(), "from-file");
        let token = resolve_token(
            Some(" from-flag ".into()),
            Some("from-env".into()),
            dir.path(),
        )
        .expect("token");
        assert_eq!(token, "from-flag");
    }

    #[test]
    fn token_uses_env_when_flag_missing() {
        let dir = tempfile::tempdir().expect("temp");
        write_token(dir.path(), "from-file");
        let token = resolve_token(None, Some(" from-env ".into()), dir.path()).expect("token");
        assert_eq!(token, "from-env");
    }

    #[test]
    fn token_reads_file_when_flag_and_env_missing() {
        let dir = tempfile::tempdir().expect("temp");
        write_token(dir.path(), " file-token \n");
        let token = resolve_token(None, None, dir.path()).expect("token");
        assert_eq!(token, "file-token");
    }

    #[test]
    fn token_missing_returns_error() {
        let dir = tempfile::tempdir().expect("temp");
        let err = resolve_token(None, Some("   ".into()), dir.path()).expect_err("missing");
        assert!(err.contains("no UI token"), "{err}");
    }

    #[test]
    fn confirm_accepts_y_yes_case_insensitive() {
        assert!(confirms("y"));
        assert!(confirms("Y"));
        assert!(confirms(" yes\n"));
        assert!(confirms("Yes"));
        assert!(!confirms("n"));
        assert!(!confirms(""));
        assert!(!confirms("yeah"));
    }

    #[test]
    fn report_formats_counts_and_nothing() {
        let empty = format_report_lines(&ReportCounts {
            killed_commands: 0,
            cancelled_commands: 0,
            paused_agents: 0,
            failures: Vec::new(),
        });
        assert_eq!(empty, ["Nothing to stop."]);
        assert!(empty[0].to_ascii_lowercase().contains("nothing to stop"));

        let full = format_report_lines(&ReportCounts {
            killed_commands: 3,
            cancelled_commands: 2,
            paused_agents: 3,
            failures: vec!["backend: pause failed".into()],
        });
        assert_eq!(
            full[0],
            "Stopped 5 commands (2 cancelled), paused 3 agents."
        );
        assert_eq!(full[1], "Failure: backend: pause failed");
    }

    #[test]
    fn preview_line_lists_counts() {
        let line = format_preview_line(&PreviewCounts {
            commands: 5,
            agents: 3,
        });
        assert_eq!(
            line,
            "Will stop 5 commands and pause 3 agents. Continue? [y/N]"
        );
    }

    fn write_token(dir: &Path, contents: &str) {
        fs::write(dir.join("ui.token"), contents).expect("write token");
    }
}
