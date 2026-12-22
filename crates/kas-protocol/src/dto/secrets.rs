//! Secret metadata and `.env*` scan/import DTOs. Values never appear here.

use crate::dto::RoleFilterDto;
use crate::ids::{AgentId, ProjectId, RepoId, SecretId, TaskId, UnixMillis};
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
    /// Who may use the secret.
    pub roles: RoleFilterDto,
    /// Creation time as Unix milliseconds.
    pub created_at: UnixMillis,
    /// Last metadata or value change as Unix milliseconds.
    pub updated_at: UnixMillis,
    /// Import path `<repo>/<relative>`; omitted for manually created secrets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<String>,
}

/// Result of one secret-use attempt, shown on the audit log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SecretUseOutcomeDto {
    /// The value was injected into a command.
    Injected,
    /// The role was not granted; the user was asked.
    WaitingForUser,
    /// The user denied the grant.
    Denied,
}

/// One recorded injection. Values and secret contents are never included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SecretUseDto {
    /// Secret that was injected.
    pub secret: SecretId,
    /// Secret name at lookup time; empty when the secret was later deleted.
    pub secret_name: String,
    /// Agent that requested the injection, if any.
    pub agent: Option<AgentId>,
    /// Agent name; omitted when the agent is gone.
    pub agent_name: Option<String>,
    /// Truncated command line stored on the audit row.
    pub command: Option<String>,
    /// When the injection was recorded, as Unix milliseconds.
    pub at: UnixMillis,
    /// Task of the requesting agent, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub task: Option<TaskId>,
    /// Injected, waiting for the user, or denied. Omitted old rows mean injected.
    #[serde(default = "injected_outcome")]
    pub outcome: SecretUseOutcomeDto,
}

fn injected_outcome() -> SecretUseOutcomeDto {
    SecretUseOutcomeDto::Injected
}

/// Working-copy status of one repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RepoStatusDto {
    /// Repository this status belongs to.
    pub repo: RepoId,
    /// Paths from `git status --porcelain`.
    pub dirty_files: u32,
    /// Commits on HEAD that the upstream does not have.
    pub ahead: u32,
    /// Commits on the upstream that HEAD does not have.
    pub behind: u32,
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
