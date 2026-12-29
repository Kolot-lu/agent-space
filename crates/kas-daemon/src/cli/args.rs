//! Command-line definition of the `kas` binary (parsing only; dispatch lives in `main`).

use super::service_args::ServiceArgs;
use crate::cli::ExecArgs;
use crate::config::default_bind_addr;
use clap::{Parser, Subcommand};
use kas_remote::DEFAULT_LISTEN;
use std::net::SocketAddr;
use std::path::PathBuf;

/// Top-level `kas` command line.
#[derive(Debug, Parser)]
#[command(name = "kas", about = "Kolot Agent Space daemon")]
pub struct Cli {
    #[command(subcommand)]
    /// Subcommand to run.
    pub command: Commands,
}

/// `kas` subcommands.
#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Open SQLite, wire adapters and serve the UI WebSocket.
    Serve(ServeArgs),
    /// Print provider and git health checks.
    Doctor,
    /// Stop all agent commands and pause every pausable agent (UI Panic).
    Panic(PanicArgs),
    /// Stop the running daemon (and the sidecar that follows it).
    Stop(StopArgs),
    /// List or restore database backups (works offline).
    Backup(BackupArgs),
    /// Resolve agent secrets and run a program with masked output.
    Exec(ExecArgs),
    /// Create a one-time code to pair another device with this daemon.
    Pair(PairArgs),
    /// List the computers paired with this daemon, or revoke one.
    Devices(DevicesArgs),
    /// Run the laptop sidecar that connects to remote devices.
    Connect(ConnectArgs),
    /// Download what a provider needs on a computer without the app.
    Provider(ProviderArgs),
    /// Install the daemon as a service that starts at boot or login.
    Service(ServiceArgs),
    /// Write projects into a `.agentspace` file (works offline).
    Export(ExportArgs),
    /// Read a `.agentspace` file (works offline).
    Import(ImportArgs),
    /// Check for a newer release and install it.
    Update(UpdateArgs),
}

/// Arguments of `kas connect`.
#[derive(Debug, clap::Args)]
pub struct ConnectArgs {
    /// Loopback address for `/control` and `/devices/<id>/ui`.
    #[arg(long, default_value_t = DEFAULT_LISTEN)]
    pub listen: SocketAddr,
    /// Data directory for `devices.json`, `client.key` and `connect.token`.
    #[arg(long)]
    pub data_dir: Option<PathBuf>,
    /// Exit once the daemon at this address stopped answering (for a sidecar the app starts).
    #[arg(long)]
    pub exit_with_daemon: Option<SocketAddr>,
}

/// Arguments of `kas export`.
#[derive(Debug, clap::Args)]
pub struct ExportArgs {
    /// Project id or name; repeat for several.
    #[arg(long = "project", conflicts_with = "all")]
    pub projects: Vec<String>,
    /// Export every project.
    #[arg(long)]
    pub all: bool,
    #[command(flatten)]
    /// Optional sections.
    pub sections: ExportSections,
    /// Output file (`.agentspace`).
    #[arg(short, long)]
    pub output: PathBuf,
    /// Data directory containing `kas.db`.
    #[arg(long)]
    pub data_dir: Option<PathBuf>,
}

/// Optional archive sections.
#[derive(Debug, clap::Args)]
pub struct ExportSections {
    /// Include agents, events, messages, feed, questions and usage.
    #[arg(long)]
    pub history: bool,
    /// Include the code index.
    #[arg(long)]
    pub index: bool,
    /// Include attachment files.
    #[arg(long)]
    pub attachments: bool,
}

/// Arguments of `kas import`.
#[derive(Debug, clap::Args)]
pub struct ImportArgs {
    /// Archive to read.
    pub file: PathBuf,
    /// Print what an import would do and change nothing.
    #[arg(long)]
    pub dry_run: bool,
    /// How every project of the archive is written.
    #[arg(long, value_enum)]
    pub mode: Option<ImportModeArg>,
    /// Where a repo comes from: `name=path`, `name=clone:<dir>` or `name=skip`; repeatable.
    #[arg(long = "repo")]
    pub repos: Vec<String>,
    /// Accept folders whose remote differs from the archived one.
    #[arg(long)]
    pub confirm_mismatch: bool,
    /// Data directory containing `kas.db`.
    #[arg(long)]
    pub data_dir: Option<PathBuf>,
}

/// `--mode` values of `kas import`.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum ImportModeArg {
    /// New ids for the project and everything in it.
    Copy,
    /// Delete the local project's data, then import with the original ids.
    Replace,
    /// Keep rows whose id exists, add the others.
    Merge,
}

/// Arguments of `kas serve`.
#[derive(Debug, clap::Args)]
pub struct ServeArgs {
    /// Bind address for the UI WebSocket (`GET /ui`).
    #[arg(long, default_value_t = default_bind_addr())]
    pub bind: SocketAddr,
    /// UI bearer token (or env `KAS_UI_TOKEN`). When unset, `{data-dir}/ui.token` is used and
    /// created on first start.
    #[arg(long, env = "KAS_UI_TOKEN")]
    pub token: Option<String>,
    /// Data directory for the database and worktrees.
    #[arg(long)]
    pub data_dir: Option<PathBuf>,
    /// Default provider id for global model defaults (`claude` when unset).
    #[arg(long, default_value = "claude")]
    pub provider: String,
    /// Allow a non-loopback `--bind`. Paired devices authenticate with signed keys; the UI token
    /// and `/mcp` stay loopback-only.
    #[arg(long)]
    pub allow_remote: bool,
    /// Accept paired devices over iroh (QUIC with NAT traversal). Opens no TCP port; the device
    /// handshake still runs inside. Default off.
    #[arg(long, env = "KAS_IROH")]
    pub iroh: bool,
    /// Self-hosted iroh relay (`https://…`); used next to the default n0 relays.
    #[arg(long, requires = "iroh")]
    pub iroh_relay: Option<String>,
    /// Do not use the n0 public relays or the n0 address lookup.
    #[arg(long, requires = "iroh")]
    pub iroh_no_default_relays: bool,
    /// Also append the log to this file (next to stderr).
    #[arg(long)]
    pub log_file: Option<PathBuf>,
    /// Set on the background copy when the login shell's PATH could not be read.
    #[arg(long, hide = true)]
    pub path_note: Option<String>,
    /// How the daemon was started.
    #[command(flatten)]
    pub mode: ServeMode,
}

/// How `kas serve` was started.
#[derive(Debug, Clone, Copy, clap::Args)]
pub struct ServeMode {
    /// Set by `kas service` units; restart after an update by exiting with code 75.
    #[arg(long)]
    pub supervised: bool,
    /// Who starts the daemon. `app`: it moves to the background (log in `<data dir>/logs`),
    /// survives the app's exit, and stops by itself after a quiet period with no app.
    #[arg(long, value_enum)]
    pub started_by: Option<StartedByArg>,
    /// Set on the background copy `--started-by app` starts.
    #[arg(long, hide = true)]
    pub detached: bool,
    /// Quiet time before an app-started daemon stops by itself.
    #[arg(long, hide = true, default_value_t = 600)]
    pub idle_exit_secs: u64,
}

/// `--started-by` values of `kas serve`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum StartedByArg {
    /// The desktop app.
    App,
    /// A service unit (same as `--supervised` for the welcome info).
    Service,
    /// By hand (the default).
    Manual,
}

impl ServeMode {
    /// Who started the process: `--supervised` means a service unit.
    #[must_use]
    pub fn started_by(self) -> kas_server::StartedBy {
        match (self.supervised, self.started_by) {
            (true, _) | (false, Some(StartedByArg::Service)) => kas_server::StartedBy::Service,
            (false, Some(StartedByArg::App)) => kas_server::StartedBy::App,
            (false, Some(StartedByArg::Manual) | None) => kas_server::StartedBy::Manual,
        }
    }

    /// Whether this process should start its background copy and exit.
    #[must_use]
    pub fn should_detach(self) -> bool {
        self.started_by() == kas_server::StartedBy::App && !self.detached
    }
}

/// How a client subcommand finds the running daemon.
#[derive(Debug, clap::Args)]
pub struct DaemonTarget {
    /// Address of the running daemon UI WebSocket (`GET /ui`).
    #[arg(long, global = true, default_value_t = default_bind_addr())]
    pub bind: SocketAddr,
    /// UI bearer token (or env `KAS_UI_TOKEN`, or `{data-dir}/ui.token`).
    #[arg(long, global = true, env = "KAS_UI_TOKEN")]
    pub token: Option<String>,
    /// Data directory that may contain `ui.token`.
    #[arg(long, global = true)]
    pub data_dir: Option<PathBuf>,
}

/// Arguments of `kas devices`.
#[derive(Debug, clap::Args)]
pub struct DevicesArgs {
    #[command(subcommand)]
    /// `list` when left out.
    pub command: Option<DevicesCommands>,
    #[command(flatten)]
    /// Running daemon to talk to.
    pub daemon: DaemonTarget,
}

/// Arguments of `kas provider`.
#[derive(Debug, clap::Args)]
pub struct ProviderArgs {
    #[command(subcommand)]
    /// What to do.
    pub command: ProviderCommands,
}

/// `kas provider` subcommands.
#[derive(Debug, clap::Subcommand)]
pub enum ProviderCommands {
    /// Download the adapter KAS starts an installed Claude Code with.
    Install {
        /// `claude`.
        provider: String,
        /// Data directory of the daemon.
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
}

/// `kas devices` subcommands.
#[derive(Debug, clap::Subcommand)]
pub enum DevicesCommands {
    /// List the paired computers (the default).
    List,
    /// Revoke a paired computer and end its open connection.
    Revoke {
        /// Its name, or the start of its key (6 characters or more).
        device: String,
    },
}

/// Arguments of `kas panic`.
#[derive(Debug, clap::Args)]
pub struct PanicArgs {
    #[command(flatten)]
    /// Running daemon to talk to.
    pub daemon: DaemonTarget,
    /// Skip the confirmation prompt.
    #[arg(long)]
    pub yes: bool,
}

/// Arguments of `kas stop`.
#[derive(Debug, clap::Args)]
pub struct StopArgs {
    #[command(flatten)]
    /// Running daemon to stop.
    pub daemon: DaemonTarget,
    /// Also stop working agents (their sessions close cleanly).
    #[arg(long)]
    pub force: bool,
    /// Where the sidecar listens; `kas stop` waits for it to follow the daemon. Without it,
    /// the default sidecar is waited for only when the default daemon is stopped.
    #[arg(long)]
    pub sidecar: Option<SocketAddr>,
}

/// Arguments of `kas update`.
#[derive(Debug, clap::Args)]
pub struct UpdateArgs {
    #[command(flatten)]
    /// Running daemon to talk to; without one the update runs on this host.
    pub daemon: DaemonTarget,
    /// Only report whether a newer release exists (exit 0 if so, 2 if not).
    #[arg(long)]
    pub check: bool,
    /// Install without asking.
    #[arg(long)]
    pub yes: bool,
}

/// Arguments of `kas pair`.
#[derive(Debug, clap::Args)]
pub struct PairArgs {
    #[command(flatten)]
    /// Running daemon to talk to.
    pub daemon: DaemonTarget,
    /// The paired device may only read.
    #[arg(long)]
    pub view_only: bool,
    /// Label for the new device.
    #[arg(long)]
    pub name: Option<String>,
}

/// Arguments of `kas backup`.
#[derive(Debug, clap::Args)]
pub struct BackupArgs {
    #[command(subcommand)]
    /// Backup action.
    pub command: BackupCommands,
    /// Data directory containing `backups/`.
    #[arg(long, global = true)]
    pub data_dir: Option<PathBuf>,
}

/// `kas backup` subcommands.
#[derive(Debug, Subcommand)]
pub enum BackupCommands {
    /// List backup files.
    List,
    /// Stage a backup to restore on next start.
    Restore {
        /// Exact backup file name.
        name: String,
    },
}
