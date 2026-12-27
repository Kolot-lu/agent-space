//! Project settings read-model DTOs. Secret values are never included.

use super::ChangeAuthorDto;
use crate::dto::{AutonomyPolicy, AutonomyState, ModelChoice};
use crate::ids::{ChangesetId, RepoId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Which slice of [`ProjectSettingsDto`] to fill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SettingsSectionDto {
    /// Every section.
    All,
    /// Role models.
    Roles,
    /// Autonomy snapshot.
    Autonomy,
    /// Rule counts.
    Rules,
    /// Secret names.
    Secrets,
    /// Repositories.
    Repos,
    /// Open changesets.
    Changesets,
}

/// Whether a role model is a project override or the inherited default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RoleModelSourceDto {
    /// A project role override is set.
    Override,
    /// The project or global default applies.
    Default,
}

/// One role and the model that currently applies to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RoleModelViewDto {
    /// Role name.
    pub role: String,
    /// Effective model, if one can be resolved.
    pub choice: Option<ModelChoice>,
    /// Override or default.
    pub source: RoleModelSourceDto,
}

/// Counts of rules currently in the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RuleCountsDto {
    /// Active rules.
    pub active: u32,
    /// Proposed rules waiting for the user.
    pub proposed: u32,
}

/// Secret metadata shown in settings. Values are never included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SecretNameViewDto {
    /// Env-style name.
    pub name: String,
    /// Repo when the secret is repo-scoped.
    pub repo: Option<RepoId>,
    /// Environment label.
    pub env: String,
    /// Short description.
    pub description: String,
}

/// One repository of the project on the settings screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RepoSettingsViewDto {
    /// Repository id.
    pub id: RepoId,
    /// Slug name.
    pub name: String,
    /// Working-copy path.
    pub path: String,
    /// Roles assigned to this repository.
    #[serde(default)]
    #[ts(as = "Option<Vec<String>>")]
    #[ts(optional)]
    pub roles: Vec<String>,
    /// Whether this is the project's primary repository.
    #[serde(default)]
    #[ts(as = "Option<bool>")]
    #[ts(optional)]
    pub primary: bool,
    /// Roles with read-only access.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>")]
    #[ts(optional)]
    pub readers: Vec<String>,
    /// Roles explicitly refused access.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>")]
    #[ts(optional)]
    pub denied: Vec<String>,
    /// Optional remote URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub remote: Option<String>,
}

/// Open changeset summary for the settings screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ChangesetBriefDto {
    /// Changeset id.
    pub id: ChangesetId,
    /// Proposal reason.
    pub reason: String,
    /// Who proposed the batch.
    pub author: ChangeAuthorDto,
    /// When the changeset was created.
    pub created_at: UnixMillis,
    /// Items currently Applied.
    pub applied: u32,
    /// Items still Pending.
    pub pending: u32,
    /// Items currently Failed.
    pub failed: u32,
}

/// Autonomy policy, state and budget use for the settings screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SettingsAutonomyDto {
    /// Stored or default policy.
    pub policy: AutonomyPolicy,
    /// Running or stopped state.
    pub state: AutonomyState,
    /// Tokens counted toward the current or last run.
    pub tokens_used: u64,
    /// Whole minutes since the run started.
    pub minutes_used: u32,
}

/// Settings snapshot. A field is `Some` only when that section was requested.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProjectSettingsDto {
    /// Role models.
    pub roles: Option<Vec<RoleModelViewDto>>,
    /// Autonomy snapshot.
    pub autonomy: Option<SettingsAutonomyDto>,
    /// Rule counts.
    pub rules: Option<RuleCountsDto>,
    /// Secret names.
    pub secrets: Option<Vec<SecretNameViewDto>>,
    /// Repositories.
    pub repos: Option<Vec<RepoSettingsViewDto>>,
    /// Open changesets, newest first.
    pub open_changesets: Option<Vec<ChangesetBriefDto>>,
}
