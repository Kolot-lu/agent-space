//! The only way these tests start the real `kas` binary.

use tokio::process::Command;

/// A command for the built `kas`. It keeps secrets in a file inside its data dir, so it never
/// opens the user's OS keychain.
pub(crate) fn test_kas() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kas"));
    command.env("KAS_SECRETS_BACKEND", "file");
    command
}
