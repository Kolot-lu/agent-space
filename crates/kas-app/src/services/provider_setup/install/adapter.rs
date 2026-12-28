//! Downloads the Claude adapter on its own, next to a Claude Code the user installed.
//!
//! Used by the setup service and by `kas provider install`, so both can run at once:
//! every download has its own staging folder and only a finished one gets its version name.

use crate::ports::{ArtifactFetcher, CancelFlag, InstallPlan, InstallProgress};
use crate::{AppError, AppResult};
use std::path::{Path, PathBuf};

/// Folder under the providers root for an adapter downloaded without Claude Code.
pub const ADAPTER_ONLY_DIR: &str = "claude-acp";

/// Puts the adapter of `plan` under `providers_root` and returns its path, plus whether
/// anything had to be downloaded.
///
/// # Errors
/// Returns plan validation, download, cancel or filesystem failures. A failed or cancelled
/// download leaves no version behind.
pub async fn download_adapter(
    plan: &InstallPlan,
    fetcher: &dyn ArtifactFetcher,
    providers_root: &Path,
    progress: &(dyn Fn(InstallProgress) + Send + Sync),
    cancel: &CancelFlag,
) -> AppResult<(PathBuf, bool)> {
    plan.validate()?;
    let versions = providers_root.join(ADAPTER_ONLY_DIR);
    let version_dir = versions.join(&plan.version);
    let adapter = version_dir.join(&plan.entry);
    if adapter.is_file() {
        return Ok((adapter, false));
    }
    let staging = versions.join(format!(
        ".staging-{}-{}",
        plan.version,
        uuid::Uuid::new_v4()
    ));
    tokio::fs::create_dir_all(&staging)
        .await
        .map_err(|source| io_error("create", &staging, &source))?;
    let result = fill(plan, fetcher, &staging, progress, cancel).await;
    let result = match result {
        Ok(()) => promote(&staging, &version_dir, &adapter).await,
        Err(err) => Err(err),
    };
    // Gone already when the rename worked.
    let _ = tokio::fs::remove_dir_all(&staging).await;
    result?;
    remove_older(&versions, &version_dir).await;
    Ok((adapter, true))
}

async fn fill(
    plan: &InstallPlan,
    fetcher: &dyn ArtifactFetcher,
    staging: &Path,
    progress: &(dyn Fn(InstallProgress) + Send + Sync),
    cancel: &CancelFlag,
) -> AppResult<()> {
    for artifact in &plan.artifacts {
        fetcher.fetch(artifact, staging, progress, cancel).await?;
    }
    if cancel.is_cancelled() {
        return Err(AppError::Validation("install cancelled".into()));
    }
    if !staging.join(&plan.entry).is_file() {
        return Err(AppError::Runtime(format!(
            "the download has no file {}",
            plan.entry.display()
        )));
    }
    Ok(())
}

async fn promote(staging: &Path, version_dir: &Path, adapter: &Path) -> AppResult<()> {
    if tokio::fs::rename(staging, version_dir).await.is_ok() {
        return Ok(());
    }
    // Another download of the same version finished first.
    if adapter.is_file() {
        return Ok(());
    }
    // A version folder without the adapter in it is of no use.
    let _ = tokio::fs::remove_dir_all(version_dir).await;
    tokio::fs::rename(staging, version_dir)
        .await
        .map_err(|source| io_error("move into place", version_dir, &source))
}

/// Removes earlier versions. Staging folders stay: another download may be filling one.
/// A version that cannot be removed (in use on Windows) is left for the next download.
async fn remove_older(versions: &Path, keep: &Path) {
    let Ok(mut entries) = tokio::fs::read_dir(versions).await else {
        return;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        if !hidden && entry.path() != keep {
            let _ = tokio::fs::remove_dir_all(entry.path()).await;
        }
    }
}

fn io_error(what: &str, path: &Path, source: &std::io::Error) -> AppError {
    AppError::Runtime(format!("{what} {}: {source}", path.display()))
}
