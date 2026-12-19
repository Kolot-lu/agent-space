//! Create the zone folder, `.gitignore` and `README.txt`. Never touches files outside the zone.

use crate::{AppError, AppResult};
use std::path::Path;

const GITIGNORE: &str = "*\n";
const README: &str = "This folder is managed by Kolot Agent Space. It holds agent worktrees, \
temporary files and command artifacts. You can free space from the Storage screen; KAS never \
touches your own project files or git branches.\n";

pub(crate) async fn ensure_zone(zone: &Path) -> AppResult<()> {
    tokio::fs::create_dir_all(zone)
        .await
        .map_err(|err| AppError::Runtime(format!("create zone {}: {err}", zone.display())))?;
    write_once(&zone.join(".gitignore"), GITIGNORE).await?;
    write_once(&zone.join("README.txt"), README).await?;
    Ok(())
}

async fn write_once(path: &Path, contents: &str) -> AppResult<()> {
    match tokio::fs::try_exists(path).await {
        Ok(true) => Ok(()),
        Ok(false) => tokio::fs::write(path, contents)
            .await
            .map_err(|err| AppError::Runtime(format!("write {}: {err}", path.display()))),
        Err(err) => Err(AppError::Runtime(format!("stat {}: {err}", path.display()))),
    }
}
