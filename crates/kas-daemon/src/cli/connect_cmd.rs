//! `kas connect`: the laptop sidecar that holds every remote device connection.

use super::panic_cmd::resolve_data_dir;
use super::ssh_opener::SshOpener;
use kas_remote::{DEFAULT_LISTEN, IrohOpener, Sidecar, SidecarOptions};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

/// CLI arguments for [`run_connect`].
#[derive(Debug, Clone)]
pub struct ConnectCliArgs {
    /// Loopback address to listen on.
    pub listen: SocketAddr,
    /// Laptop data dir for `devices.json`, `client.key` and `connect.token`.
    pub data_dir: Option<PathBuf>,
    /// Exit once the daemon at this address stopped answering.
    pub exit_with_daemon: Option<SocketAddr>,
}

impl Default for ConnectCliArgs {
    fn default() -> Self {
        Self {
            listen: DEFAULT_LISTEN,
            data_dir: None,
            exit_with_daemon: None,
        }
    }
}

/// Runs the sidecar until Ctrl-C or SIGTERM, then closes every forward.
pub async fn run_connect(args: ConnectCliArgs) -> ExitCode {
    match run(args).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

async fn run(args: ConnectCliArgs) -> Result<(), String> {
    let data_dir = resolve_data_dir(args.data_dir)?;
    let opener = IrohOpener::for_data_dir(&data_dir, Arc::new(SshOpener::new(data_dir.clone())))
        .map_err(|err| err.to_string())?;
    let pid_dir = data_dir.clone();
    let mut options = SidecarOptions::new(data_dir, Arc::new(opener));
    options.listen = args.listen;
    let sidecar = Sidecar::bind(options)
        .await
        .map_err(|err| err.to_string())?;
    let bound = sidecar.local_addr().map_err(|err| err.to_string())?;
    tracing::info!(%bound, "sidecar listening");
    println!("kas connect: ws://{bound}/control and ws://{bound}/devices/<id>/ui");
    super::sidecar_pid::write(&pid_dir);
    let served = sidecar
        .serve(stop_signal(args.exit_with_daemon))
        .await
        .map_err(|err| err.to_string());
    super::sidecar_pid::remove(&pid_dir);
    served
}

/// Ctrl-C / SIGTERM, or the followed daemon going away (three missed checks two seconds apart).
async fn stop_signal(daemon: Option<SocketAddr>) {
    let Some(daemon) = daemon else {
        return super::shutdown::signal().await;
    };
    tokio::select! {
        () = super::shutdown::signal() => {},
        () = super::port_probe::stopped_answering(daemon, Duration::from_secs(2), 3) => {
            tracing::info!(%daemon, "the daemon stopped; the sidecar stops too");
        },
    }
}
