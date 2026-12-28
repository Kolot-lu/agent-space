//! Command-line definition of `kas service`.

use super::args::ServeArgs;
use clap::Subcommand;
use std::path::PathBuf;

/// Arguments of `kas service`.
#[derive(Debug, clap::Args)]
pub struct ServiceArgs {
    #[command(subcommand)]
    /// Service action.
    pub command: ServiceCommands,
    /// Use the system-wide systemd unit instead of the user unit (Linux, needs root).
    #[arg(long, global = true)]
    pub system: bool,
}

/// `kas service` subcommands.
#[derive(Debug, Subcommand)]
pub enum ServiceCommands {
    /// Install the daemon as a service that starts at boot or login, and start it.
    Install(ServiceInstallArgs),
    /// Stop the service and remove it; the data directory stays.
    Uninstall(ServiceDataArgs),
    /// Show whether the service is installed and running.
    Status(ServiceDataArgs),
    /// Show the daemon log.
    Logs(ServiceLogsArgs),
}

/// Arguments of `kas service install`: the `kas serve` flags the service will run with.
#[derive(Debug, clap::Args)]
pub struct ServiceInstallArgs {
    #[command(flatten)]
    /// Flags passed to `kas serve` (`--token` is refused).
    pub serve: ServeArgs,
    /// Print the unit and the commands, and change nothing.
    #[arg(long)]
    pub dry_run: bool,
    /// Accept a system service that runs as root (`--system` under sudo).
    #[arg(long)]
    pub allow_root: bool,
}

/// A data directory for the subcommands that read the service files.
#[derive(Debug, clap::Args)]
pub struct ServiceDataArgs {
    /// Data directory the service was installed with.
    #[arg(long)]
    pub data_dir: Option<PathBuf>,
}

/// Arguments of `kas service logs`.
#[derive(Debug, clap::Args)]
pub struct ServiceLogsArgs {
    #[command(flatten)]
    /// Where the logs are.
    pub target: ServiceDataArgs,
    /// Number of lines to show.
    #[arg(long, default_value_t = 100)]
    pub lines: usize,
}
