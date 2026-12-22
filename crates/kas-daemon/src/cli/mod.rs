//! Thin CLI clients that talk to a running daemon over the UI WebSocket.

mod backup_cmd;
mod exec_cmd;
mod pair_cmd;
mod panic_cmd;
mod ui_client;

pub use backup_cmd::{BackupCliArgs, run_backup_list, run_backup_restore};
pub use exec_cmd::{ExecArgs, run_exec, run_exec_io};
pub use pair_cmd::{PairCliArgs, run_pair, run_pair_io};
pub use panic_cmd::{PanicCliArgs, run_panic_cli, run_panic_cli_io};
