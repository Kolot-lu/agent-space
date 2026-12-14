//! Project-owned asset files under `<data>/projects/<id>/`.

use crate::AppResult;
use kas_domain::ProjectId;
use std::path::Path;

/// Reads and writes project asset files (icons) in the app data directory.
#[async_trait::async_trait]
pub trait ProjectAssets: Send + Sync {
    /// Decodes PNG/JPEG (≤ 5 MB), center-crops to a square, resizes to 256×256,
    /// writes `icon.png`, and returns the file name. Replaces an existing icon atomically.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] for oversized or undecodable input,
    /// or runtime/storage failures.
    async fn save_icon(&self, project: ProjectId, source: &Path) -> AppResult<String>;

    /// Reads an icon file by name. The name must not contain path separators.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] for invalid names,
    /// [`crate::AppError::NotFound`] when missing, or storage failures.
    async fn read_icon(&self, project: ProjectId, file: &str) -> AppResult<Vec<u8>>;

    /// Removes the project's asset directory (called on project delete).
    ///
    /// # Errors
    /// Returns storage failures; missing directories are not an error.
    async fn remove_project_assets(&self, project: ProjectId) -> AppResult<()>;
}
