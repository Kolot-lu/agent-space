//! Secret metadata and `.env*` scan/import DTOs. Values never appear here.

use crate::ids::{ProjectId, RepoId, SecretId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Project or repository scope of a secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SecretScopeDto {
    /// Visible to the whole project.
    Project,
    /// Bound to one repository of the project.
    Repo {
        /// Repository the secret belongs to.
        repo: RepoId,
    },
}

/// Secret metadata. The value is never included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SecretDto {
    /// Secret id.
    pub id: SecretId,
    /// Owning project.
    pub project: ProjectId,
    /// Env-var style name.
    pub name: String,
    /// Short description shown to agents.
    pub description: String,
    /// Project or repo scope.
    pub scope: SecretScopeDto,
    /// Environment label.
    pub env: String,
    /// Creation time as Unix milliseconds.
    pub created_at: UnixMillis,
    /// Last metadata or value change as Unix milliseconds.
    pub updated_at: UnixMillis,
}

/// One key found in an `.env*` file. Values are never included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EnvKeyDto {
    /// Raw key from the file.
    pub name: String,
    /// Whether `name` matches the secret-name pattern.
    pub valid_name: bool,
    /// Whether a matching secret already exists for this repo/env.
    pub imported: bool,
}

/// One `.env*` file found while scanning a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EnvFindingDto {
    /// Repository that contains the file.
    pub repo: RepoId,
    /// Path relative to the repository root.
    pub relative: String,
    /// Environment derived from the file name.
    pub env: String,
    /// Whether git tracks the file.
    pub tracked: bool,
    /// Whether the file is an example (names listed, values never imported).
    pub example: bool,
    /// Keys in file order.
    pub keys: Vec<EnvKeyDto>,
    /// Invalid or empty assignments skipped while parsing.
    pub skipped_lines: usize,
}

/// One key chosen for import. The value always comes from the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EnvImportItemDto {
    /// Secret name to import.
    pub name: String,
    /// Description stored with the secret.
    pub description: String,
}
