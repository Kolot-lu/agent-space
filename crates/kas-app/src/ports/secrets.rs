//! Secret metadata persistence and `.env*` file access.

use crate::AppResult;
use kas_domain::{ProjectId, Secret, SecretId, SecretValue};
use std::path::{Path, PathBuf};

/// Persists secret metadata. Values live in [`super::SecretStore`].
#[async_trait::async_trait]
pub trait SecretRepo: Send + Sync {
    /// Inserts or replaces metadata for `secret.id`.
    ///
    /// # Errors
    /// Returns storage failures.
    async fn save(&self, secret: &Secret) -> AppResult<()>;

    /// Loads one secret by id.
    ///
    /// # Errors
    /// Returns storage failures.
    async fn get(&self, id: SecretId) -> AppResult<Option<Secret>>;

    /// Lists a project's secrets ordered by name, then env.
    ///
    /// # Errors
    /// Returns storage failures.
    async fn list_by_project(&self, project: ProjectId) -> AppResult<Vec<Secret>>;

    /// Deletes metadata. Missing ids succeed.
    ///
    /// # Errors
    /// Returns storage failures.
    async fn delete(&self, id: SecretId) -> AppResult<()>;
}

/// One `.env*` file discovered in a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvFile {
    /// Path relative to the repository root.
    pub relative: PathBuf,
    /// Whether git tracks the file.
    pub tracked: bool,
    /// Whether the name is an example/sample/template/dist file.
    pub example: bool,
}

/// Parsed dotenv pairs. `Debug` prints keys only.
#[derive(Clone, PartialEq, Eq)]
pub struct ParsedEnv {
    /// `KEY` / value pairs in file order.
    pub pairs: Vec<(String, SecretValue)>,
    /// Lines that were not a valid assignment, plus empty values that cannot be stored.
    pub skipped_lines: usize,
}

impl std::fmt::Debug for ParsedEnv {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let keys: Vec<&str> = self.pairs.iter().map(|(key, _)| key.as_str()).collect();
        formatter
            .debug_struct("ParsedEnv")
            .field("keys", &keys)
            .field("skipped_lines", &self.skipped_lines)
            .finish()
    }
}

/// Reads `.env*` files of a repository. Adapter lives in `kas-runtime`.
#[async_trait::async_trait]
pub trait EnvFiles: Send + Sync {
    /// `.env` and `.env.*` in the repo root and first-level subfolders.
    ///
    /// # Errors
    /// Returns filesystem failures.
    async fn find(&self, repo_root: &Path) -> AppResult<Vec<EnvFile>>;

    /// Parsed key/value pairs. Values never leave this call except as [`SecretValue`].
    ///
    /// # Errors
    /// Returns filesystem or validation failures.
    async fn read(&self, repo_root: &Path, relative: &Path) -> AppResult<ParsedEnv>;

    /// Deletes the file. Refuses when git tracks it or the path is outside the repo.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] when the file is tracked or outside the repo,
    /// or filesystem failures.
    async fn delete(&self, repo_root: &Path, relative: &Path) -> AppResult<()>;
}
