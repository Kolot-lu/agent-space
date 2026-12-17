//! Thin CLI clients that talk to a running daemon over the UI WebSocket.

mod panic_cmd;
mod ui_client;

pub use panic_cmd::{PanicCliArgs, run_panic_cli, run_panic_cli_io};
