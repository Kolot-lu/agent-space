//! `kas pair`: ask the running daemon for a one-time pairing code.

use super::panic_cmd::resolve_token;
use super::ui_client::request_once;
use crate::config::{default_bind_addr, default_data_dir};
use kas_protocol::{Command, CommandOutput, DevicePermission, PairingCodeDto};
use std::io::{self, Write};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const EXIT_FAILED: u8 = 2;

/// CLI arguments for [`run_pair`].
#[derive(Debug, Clone)]
pub struct PairCliArgs {
    /// Daemon bind address (`ws://{bind}/ui`).
    pub bind: SocketAddr,
    /// Explicit UI token (`--token` or env `KAS_UI_TOKEN`).
    pub token: Option<String>,
    /// Data directory that may contain `ui.token`.
    pub data_dir: Option<PathBuf>,
    /// Create a view-only device instead of a full one.
    pub view_only: bool,
    /// Label for the new device.
    pub name: Option<String>,
}

impl Default for PairCliArgs {
    fn default() -> Self {
        Self {
            bind: default_bind_addr(),
            token: None,
            data_dir: None,
            view_only: false,
            name: None,
        }
    }
}

/// Runs `kas pair`, printing the code and how to verify the daemon.
pub async fn run_pair(args: PairCliArgs) -> ExitCode {
    let mut out = io::stdout();
    let mut err = io::stderr();
    ExitCode::from(run_pair_io(args, &mut out, &mut err).await)
}

/// Testable entry: same behaviour as [`run_pair`] with injectable output.
pub async fn run_pair_io(args: PairCliArgs, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    match request_code(args).await {
        Ok(code) => {
            for line in format_lines(&code) {
                let _ = writeln!(out, "{line}");
            }
            0
        }
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            EXIT_FAILED
        }
    }
}

async fn request_code(args: PairCliArgs) -> Result<PairingCodeDto, String> {
    let data_dir = match args.data_dir {
        Some(path) => path,
        None => default_data_dir().map_err(|err| err.to_string())?,
    };
    let token = resolve_token(args.token, None, &data_dir)?;
    let permission = if args.view_only {
        DevicePermission::ViewOnly
    } else {
        DevicePermission::Full
    };
    let command = Command::CreatePairingCode {
        permission,
        name: args.name,
    };
    match request_once(args.bind, &token, command)
        .await
        .map_err(|err| err.to_string())?
    {
        CommandOutput::PairingCode { code } => Ok(code),
        other => Err(format!("unexpected response: {other:?}")),
    }
}

fn format_lines(code: &PairingCodeDto) -> Vec<String> {
    let permission = match code.permission {
        DevicePermission::Full => "full",
        DevicePermission::ViewOnly => "view only",
    };
    vec![
        format!("Pairing code: {}", code.code),
        format!("Valid until:  {} (single use)", expiry(code)),
        format!("Permission:   {permission}"),
        format!("Daemon:       {}", code.daemon_name),
        format!("Fingerprint:  {}", code.fingerprint),
        format!("Link:         {}", code.link),
        "Check that the fingerprint matches what the app shows before you confirm.".to_owned(),
    ]
}

fn expiry(code: &PairingCodeDto) -> String {
    let nanos = i128::from(code.expires_at.0) * 1_000_000;
    OffsetDateTime::from_unix_timestamp_nanos(nanos)
        .ok()
        .and_then(|at| at.format(&Rfc3339).ok())
        .unwrap_or_else(|| "in about 10 minutes".to_owned())
}
