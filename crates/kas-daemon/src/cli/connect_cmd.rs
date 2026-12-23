//! `kas connect`: the laptop sidecar that holds every remote device connection.

use super::panic_cmd::resolve_data_dir;
use super::ssh_opener::SshOpener;
use kas_remote::{DEFAULT_LISTEN, IrohOpener, Sidecar, SidecarOptions};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

/// CLI arguments for [`run_connect`].
#[derive(Debug, Clone)]
pub struct ConnectCliArgs {
    /// Loopback address to listen on.
    pub listen: SocketAddr,
    /// Laptop data dir for `devices.json`, `client.key` and `connect.token`.
    pub data_dir: Option<PathBuf>,
}

impl Default for ConnectCliArgs {
    fn default() -> Self {
        Self {
            listen: DEFAULT_LISTEN,
            data_dir: None,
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
    let mut options = SidecarOptions::new(data_dir, Arc::new(opener));
    options.listen = args.listen;
    let sidecar = Sidecar::bind(options)
        .await
        .map_err(|err| err.to_string())?;
    let bound = sidecar.local_addr().map_err(|err| err.to_string())?;
    tracing::info!(%bound, "sidecar listening");
    println!("kas connect: ws://{bound}/control and ws://{bound}/devices/<id>/ui");
    sidecar
        .serve(super::shutdown::signal())
        .await
        .map_err(|err| err.to_string())
}
