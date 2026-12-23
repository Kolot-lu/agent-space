//! `kas update`: check for a newer release and install it, through the running daemon when
//! there is one and on this host otherwise.

mod daemon;
mod offline;

use super::panic_cmd::{resolve_data_dir, resolve_token};
use super::ui_client::{UiClientError, request_once};
use crate::config::default_bind_addr;
use crate::update::UpdateOptions;
use kas_protocol::Command;
use std::io::{self, BufRead, IsTerminal, Write};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;

/// CLI arguments for [`run_update_cli`].
#[derive(Debug, Clone)]
pub struct UpdateCliArgs {
    /// Daemon bind address (`ws://{bind}/ui`).
    pub bind: SocketAddr,
    /// Explicit UI token (`--token`).
    pub token: Option<String>,
    /// Data directory that may contain `ui.token`.
    pub data_dir: Option<PathBuf>,
    /// Only report whether an update exists.
    pub check: bool,
    /// Skip the confirmation prompt.
    pub yes: bool,
}

impl Default for UpdateCliArgs {
    fn default() -> Self {
        Self {
            bind: default_bind_addr(),
            token: None,
            data_dir: None,
            check: false,
            yes: false,
        }
    }
}

/// The update was installed (or, with `--check`, one is available).
const EXIT_UPDATED: u8 = 0;
const EXIT_ERROR: u8 = 1;
const EXIT_NO_UPDATE: u8 = 2;

/// Terminal side of the command: prompts and messages.
pub(super) struct Io<'a> {
    input: &'a mut dyn BufRead,
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
    /// Ask before installing; false for `--yes` and for non-interactive stdin.
    ask: bool,
}

impl Io<'_> {
    pub(super) fn say(&mut self, line: &str) {
        let _ = writeln!(self.out, "{line}");
        let _ = self.out.flush();
    }

    pub(super) fn fail(&mut self, line: &str) -> u8 {
        let _ = writeln!(self.err, "error: {line}");
        EXIT_ERROR
    }

    pub(super) fn up_to_date(&mut self, current: &str) -> u8 {
        self.say(&format!("kas {current} is up to date"));
        EXIT_NO_UPDATE
    }

    pub(super) fn announce(&mut self, current: &str, next: &str) {
        self.say(&format!("update available: {current} -> {next}"));
    }

    /// Whether the user agrees to install `next`.
    pub(super) fn confirmed(&mut self, next: &str) -> bool {
        if !self.ask {
            return true;
        }
        let _ = write!(self.out, "Install {next} now? [y/N] ");
        let _ = self.out.flush();
        let mut line = String::new();
        if self.input.read_line(&mut line).is_err() {
            return false;
        }
        matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
    }
}

/// Runs `kas update`.
pub async fn run_update_cli(args: UpdateCliArgs, options: UpdateOptions) -> ExitCode {
    let (mut out, mut err) = (io::stdout(), io::stderr());
    let terminal = io::stdin().is_terminal();
    let code = run_update_cli_io(
        args,
        options,
        &mut io::stdin().lock(),
        &mut out,
        &mut err,
        terminal,
    )
    .await;
    ExitCode::from(code)
}

/// Testable entry: same behaviour as [`run_update_cli`] with injectable IO.
///
/// Exit codes: 0 updated (with `--check`: an update is available), 2 nothing newer, 1 error.
pub async fn run_update_cli_io(
    args: UpdateCliArgs,
    options: UpdateOptions,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
    stdin_is_terminal: bool,
) -> u8 {
    let mut io = Io {
        input,
        out,
        err,
        ask: !args.yes && stdin_is_terminal,
    };
    let data_dir = match resolve_data_dir(args.data_dir) {
        Ok(path) => path,
        Err(message) => return io.fail(&message),
    };
    // No token means no daemon has ever run here: update on this host.
    if let Ok(token) = resolve_token(args.token, None, &data_dir) {
        match request_once(args.bind, &token, Command::GetUpdateStatus).await {
            Ok(_) => return daemon::run(args.bind, &token, args.check, &mut io).await,
            Err(UiClientError::Unreachable { .. }) => {}
            Err(error) => return io.fail(&error.to_string()),
        }
    }
    offline::run(&options, &data_dir, args.check, &mut io).await
}
