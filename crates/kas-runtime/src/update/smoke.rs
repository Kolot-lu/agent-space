//! Smoke test of a staged binary: it must run and report the version we expect.

use super::Version;
use crate::{ProcessRunner, RuntimeError};
use std::path::Path;
use std::time::Duration;

/// How long `<binary> --version` may take.
pub const SMOKE_TIMEOUT: Duration = Duration::from_secs(10);

/// Runs `<staged> --version` and checks that exit code 0 came with `expected` as one of the
/// whitespace-separated tokens of the output (not a substring: `1.2.30` is not `1.2.3`).
///
/// # Errors
/// Fails when the binary cannot start, exits non-zero, prints another version, or does not
/// finish within [`SMOKE_TIMEOUT`] (the process tree is then killed).
pub async fn smoke_test(staged: &Path, expected: &Version) -> Result<(), RuntimeError> {
    smoke_with_timeout(staged, expected, SMOKE_TIMEOUT).await
}

pub(super) async fn smoke_with_timeout(
    staged: &Path,
    expected: &Version,
    timeout: Duration,
) -> Result<(), RuntimeError> {
    let cwd = staged.parent().unwrap_or_else(|| Path::new("."));
    let child = ProcessRunner::new()
        .spawn(staged, &["--version"], cwd, &[])
        .await?;
    let run = async {
        let mut output = String::new();
        while let Some(line) = child.next_line().await {
            output.push_str(&line.text);
            output.push('\n');
        }
        let code = child.wait().await?;
        Ok::<_, RuntimeError>((code, output))
    };
    let Ok(result) = tokio::time::timeout(timeout, run).await else {
        let _ = child.kill_tree().await;
        return Err(RuntimeError::message(
            "new binary did not answer --version in time",
        ));
    };
    let (code, output) = result?;
    let want = expected.to_string();
    let reports_version = output
        .split_whitespace()
        .any(|token| token.strip_prefix('v').unwrap_or(token) == want);
    if code == Some(0) && reports_version {
        Ok(())
    } else {
        Err(RuntimeError::message(format!(
            "new binary failed the --version check (expected {want})"
        )))
    }
}
