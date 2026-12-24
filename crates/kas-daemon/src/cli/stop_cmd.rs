//! `kas stop`: ask the local daemon to shut down, wait until it is gone, and wait for the
//! sidecar that follows it (`kas connect --exit-with-daemon`).

use super::panic_cmd::{resolve_data_dir, resolve_token};
use super::port_probe::{gone, listening};
use super::ui_client::{UiClientError, request_once};
use crate::config::default_bind_addr;
use kas_protocol::{Command, CommandOutput, ErrorCode};
use kas_remote::DEFAULT_LISTEN;
use std::{
    io::{self, Write},
    net::SocketAddr,
    path::PathBuf,
    process::ExitCode,
    time::Duration,
};

/// CLI arguments for [`run_stop`].
#[derive(Debug, Clone)]
pub struct StopCliArgs {
    /// Stop working agents too.
    pub force: bool,
    /// Where the daemon to stop listens.
    pub bind: SocketAddr,
    /// The UI token from the command line or `KAS_UI_TOKEN`; else read from the data folder.
    pub token: Option<String>,
    /// The daemon's data folder (its `ui.token`); the default one when unset.
    pub data_dir: Option<PathBuf>,
    /// Where the sidecar that follows this daemon listens; waited for when it answered
    /// before the stop. `None`: no sidecar follows it.
    pub sidecar: Option<SocketAddr>,
    /// How long to wait for each process to go.
    pub wait: Duration,
}

const EXIT_OK: u8 = 0;
const EXIT_NOT_RUNNING: u8 = 1;
const EXIT_FAILED: u8 = 2;
const EXIT_BUSY: u8 = 3;

/// The sidecar that follows the daemon on `bind`: the given one, else the default sidecar
/// when `bind` is the default daemon (the app starts it to follow only that one).
#[must_use]
pub fn followed_sidecar(bind: SocketAddr, sidecar: Option<SocketAddr>) -> Option<SocketAddr> {
    sidecar.or_else(|| (bind == default_bind_addr()).then_some(DEFAULT_LISTEN))
}

/// Runs `kas stop` on the real streams.
pub async fn run_stop(args: StopCliArgs) -> ExitCode {
    let code = run_stop_io(args, &mut io::stdout(), &mut io::stderr()).await;
    ExitCode::from(code)
}

/// Testable entry of [`run_stop`]: exit 0 stopped, 1 nothing running, 2 failed, 3 work pending.
pub async fn run_stop_io(args: StopCliArgs, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    if !listening(args.bind).await {
        let _ = writeln!(err, "error: no KAS daemon is running on {}", args.bind);
        return EXIT_NOT_RUNNING;
    }
    let token = match resolve_data_dir(args.data_dir)
        .and_then(|data_dir| resolve_token(args.token, None, &data_dir))
    {
        Ok(token) => token,
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            return EXIT_FAILED;
        }
    };
    let sidecar = match args.sidecar {
        Some(addr) if listening(addr).await => Some(addr),
        _ => None,
    };
    let command = Command::Shutdown { force: args.force };
    match request_once(args.bind, &token, command).await {
        Ok(CommandOutput::Done) => {}
        Ok(other) => {
            let _ = writeln!(err, "error: unexpected answer to shutdown: {other:?}");
            return EXIT_FAILED;
        }
        Err(UiClientError::Refused {
            code: ErrorCode::Busy,
            ..
        }) => {
            let _ = writeln!(
                err,
                "error: work is in progress (agents, commands or merges); run `kas stop --force` to stop it and the daemon"
            );
            return EXIT_BUSY;
        }
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            return EXIT_FAILED;
        }
    }
    if !gone(args.bind, args.wait).await {
        let _ = writeln!(
            err,
            "error: the daemon accepted the stop but still listens on {} after {}s",
            args.bind,
            args.wait.as_secs()
        );
        return EXIT_FAILED;
    }
    let _ = writeln!(out, "KAS daemon stopped.");
    if let Some(sidecar) = sidecar {
        if gone(sidecar, args.wait).await {
            let _ = writeln!(out, "Sidecar stopped.");
        } else {
            let _ = writeln!(
                out,
                "A sidecar still listens on {sidecar}: it was started by hand; stop it with Ctrl+C."
            );
        }
    }
    EXIT_OK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_default_daemon_has_the_default_sidecar() {
        let other: SocketAddr = "127.0.0.1:9420".parse().expect("addr");
        let given: SocketAddr = "127.0.0.1:9430".parse().expect("addr");
        assert_eq!(
            followed_sidecar(default_bind_addr(), None),
            Some(DEFAULT_LISTEN)
        );
        assert_eq!(followed_sidecar(other, None), None);
        assert_eq!(followed_sidecar(other, Some(given)), Some(given));
    }
}
