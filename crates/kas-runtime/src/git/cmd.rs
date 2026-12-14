//! Shared git subprocess helper.

use crate::RuntimeError;
use std::ffi::OsStr;
use std::path::Path;
use std::process::Stdio;
use tokio::process::Command;

/// Runs `git` with `args` in `cwd` and returns stdout on success.
pub(crate) async fn git(cwd: &Path, args: &[&str]) -> Result<String, RuntimeError> {
    git_with_env(cwd, args, &[]).await
}

/// Runs `git` with extra environment variables (for identity-isolation tests).
pub(crate) async fn git_with_env(
    cwd: &Path,
    args: &[&str],
    extra_env: &[(&str, &OsStr)],
) -> Result<String, RuntimeError> {
    let mut command = Command::new("git");
    command
        .args(args)
        .current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in extra_env {
        command.env(key, value);
    }
    let output = command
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
