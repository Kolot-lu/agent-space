//! Thin CLI clients that talk to a running daemon over the UI WebSocket.

mod args;
mod backup_cmd;
mod connect_cmd;
mod devices_cmd;
mod exec_cmd;
mod export_cmd;
mod import_cmd;
mod pair_cmd;
mod panic_cmd;
mod port_probe;
mod provider_cmd;
mod serve_detach;
mod serve_token;
mod service_args;
mod service_cmd;
mod service_env;
mod shutdown;
mod sidecar_pid;
mod ssh_opener;
mod stop_cmd;
mod ui_client;
mod update_cmd;

pub use args::{
    BackupArgs, BackupCommands, Cli, Commands, ConnectArgs, DaemonTarget, DevicesArgs,
    DevicesCommands, ExportArgs, ExportSections, ImportArgs, ImportModeArg, PairArgs, PanicArgs,
    ProviderArgs, ProviderCommands, ServeArgs, ServeMode, StartedByArg, StopArgs, UpdateArgs,
};
pub use backup_cmd::{BackupCliArgs, run_backup_list, run_backup_restore};
pub use connect_cmd::{ConnectCliArgs, run_connect};
pub use devices_cmd::{DevicesAction, DevicesCliArgs, run_devices, run_devices_io};
pub use exec_cmd::{ExecArgs, run_exec, run_exec_io};
pub use export_cmd::{
    ExportCliArgs, run_export, run_export_io, run_import_dry_run, run_inspect_io,
};
pub use import_cmd::{ImportCliArgs, run_import, run_import_io};
pub use pair_cmd::{PairCliArgs, run_pair, run_pair_io};
pub use panic_cmd::{PanicCliArgs, run_panic_cli, run_panic_cli_io};
pub use provider_cmd::{ProviderInstallEnv, run_provider_install, run_provider_install_io};
pub use serve_detach::{background_log, launch as launch_background};
pub use serve_token::serve_token;
pub use service_args::{
    ServiceArgs, ServiceCommands, ServiceDataArgs, ServiceInstallArgs, ServiceLogsArgs,
};
pub use service_cmd::{ServiceContext, run_service, run_service_io};
pub use stop_cmd::{StopCliArgs, followed_sidecar, run_stop, run_stop_io};
pub use update_cmd::{UpdateCliArgs, run_update_cli, run_update_cli_io};

/// Waits for Ctrl-C or SIGTERM; shared by `kas serve` and `kas connect`.
pub use shutdown::signal as shutdown_signal;
