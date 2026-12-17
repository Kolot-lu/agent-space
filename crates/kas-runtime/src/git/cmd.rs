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
    let result = git_raw(cwd, args, extra_env).await?;
    if result.status_success {
        Ok(result.stdout)
    } else {
        Err(RuntimeError::message(format!(
            "git {} failed: {}",
            args.join(" "),
            result.stderr
        )))
    }
}

/// Outcome of a git subprocess, including non-zero exits.
pub(crate) struct GitOutput {
    pub(crate) stdout: String,
    pub(crate) stderr: String,
    pub(crate) status_success: bool,
    pub(crate) code: Option<i32>,
}

/// Runs `git` and returns stdout/stderr even when the exit status is non-zero.
pub(crate) async fn git_raw(
    cwd: &Path,
    args: &[&str],
    extra_env: &[(&str, &OsStr)],
) -> Result<GitOutput, RuntimeError> {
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
    Ok(GitOutput {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        status_success: output.status.success(),
        code: output.status.code(),
    })
}
