//! `kas panic`: stop all agent work via the UI protocol.

mod preview;

pub(super) use preview::{UI_TOKEN_FILE, resolve_token};

#[cfg(test)]
mod tests;

use crate::config::{default_bind_addr, default_data_dir};
use preview::{confirms, format_preview_line, format_report_lines, request_panic, request_preview};
use std::io::{self, BufRead, IsTerminal, Write};
use std::net::SocketAddr;
use std::path::PathBuf;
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

pub(super) fn resolve_data_dir(explicit: Option<PathBuf>) -> Result<PathBuf, String> {
    match explicit {
        Some(path) => Ok(path),
        None => default_data_dir().map_err(|err| err.to_string()),
    }
}
