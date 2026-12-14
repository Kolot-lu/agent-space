//! Shared git subprocess helper.

use crate::RuntimeError;
use std::path::Path;
use std::process::Stdio;
use tokio::process::Command;

/// Runs `git` with `args` in `cwd` and returns stdout on success.
pub(crate) async fn git(cwd: &Path, args: &[&str]) -> Result<String, RuntimeError> {
    let output = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|source| RuntimeError::io(format!("git {}", args.join(" ")), source))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(RuntimeError::message(format!(
            "git {} failed: {stderr}",
            args.join(" ")
        )))
    }
}
