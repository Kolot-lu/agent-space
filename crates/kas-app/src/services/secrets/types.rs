//! Request and result types for [`super::SecretsService`].

use kas_domain::{RepoId, RoleFilter, SecretEnv, SecretName, SecretScope};
use std::path::PathBuf;

/// Fields required to create a secret. The value is passed separately.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSecret {
    /// Env-var style name.
    pub name: SecretName,
    /// Short description shown to agents.
    pub description: String,
    /// Project or repo scope.
    pub scope: SecretScope,
    /// Environment label.
    pub env: SecretEnv,
    /// Who may use the secret. `None` means every role.
    pub roles: Option<RoleFilter>,
}

/// One key found in an `.env*` file. Values are never included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvKey {
    /// Raw key from the file.
    pub name: String,
    /// Whether `name` matches [`SecretName`].
    pub valid_name: bool,
    /// Whether a matching secret already exists for this repo/env.
    pub imported: bool,
}

/// One `.env*` file found while scanning a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvFinding {
    /// Repository that contains the file.
    pub repo: RepoId,
    /// Path relative to the repository root.
    pub relative: PathBuf,
    /// Environment derived from the file name.
    pub env: SecretEnv,
    /// Whether git tracks the file.
    pub tracked: bool,
    /// Whether the file is an example (names listed, values never imported).
    pub example: bool,
    /// Keys in file order.
    pub keys: Vec<EnvKey>,
    /// Invalid or empty assignments skipped while parsing.
    pub skipped_lines: usize,
}

/// One key chosen for import. The value always comes from the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvImportItem {
    /// Secret name to import.
    pub name: SecretName,
    /// Description stored with the secret.
    pub description: String,
}

/// Import request. There is no caller-supplied value field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvImport {
    /// Repository that owns the file.
    pub repo: RepoId,
    /// Path relative to the repository root.
    pub relative: PathBuf,
    /// Environment label for the imported secrets.
    pub env: SecretEnv,
    /// Keys to import with descriptions.
    pub items: Vec<EnvImportItem>,
    /// When false, existing secrets are left unchanged.
    pub overwrite: bool,
    /// Delete the source file after every value is stored.
    pub delete_source: bool,
}

/// Outcome of [`super::SecretsService::import_env`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvImportResult {
    /// Names stored or overwritten.
    pub imported: Vec<SecretName>,
    /// Names left unchanged because they already existed.
    pub skipped_existing: Vec<SecretName>,
    /// Whether the source file was deleted.
    pub deleted_source: bool,
}
