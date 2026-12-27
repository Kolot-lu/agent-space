//! Read-model types for project settings and per-agent settings.

use crate::services::AutonomySnapshot;
use kas_domain::{ChangeAuthor, ChangesetId, ModelChoice, RepoId, RoleName, SecretEnv, SecretName};
use std::path::PathBuf;
use time::OffsetDateTime;

/// Which slice of [`ProjectSettingsView`] to fill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    /// Every section.
    All,
    /// Role model overrides and defaults.
    Roles,
    /// Autonomy snapshot.
    Autonomy,
    /// Active and proposed rule counts.
    Rules,
    /// Secret names without values.
    Secrets,
    /// Project repositories.
    Repos,
    /// Open changesets.
    Changesets,
}

/// Whether a role model is a project override or the inherited default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleModelSource {
    /// [`crate::SettingsService::role_override`] is set.
    Override,
    /// No role override; the project or global default applies.
    Default,
}

/// One role and the model that currently applies to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleModelView {
    /// Role name.
    pub role: RoleName,
    /// Effective model, if one can be resolved.
    pub choice: Option<ModelChoice>,
    /// Override or default.
    pub source: RoleModelSource,
}

/// Counts of rules currently in the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleCounts {
    /// Active rules.
    pub active: u32,
    /// Proposed rules waiting for the user.
    pub proposed: u32,
}

/// Secret metadata shown in settings. Values are never included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretNameView {
    /// Env-style name.
    pub name: SecretName,
    /// Repo when the secret is repo-scoped.
    pub repo: Option<RepoId>,
    /// Environment label.
    pub env: SecretEnv,
    /// Short description.
    pub description: String,
}

/// One repository of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoView {
    /// Repository id.
    pub id: RepoId,
    /// Slug name.
    pub name: String,
    /// Working-copy path.
    pub path: PathBuf,
    /// Roles assigned to this repository.
    pub roles: Vec<String>,
    /// Whether this is the project's primary repository.
    pub primary: bool,
    /// Roles with read-only access.
    pub readers: Vec<String>,
    /// Roles explicitly refused access.
    pub denied: Vec<String>,
    /// Optional remote URL.
    pub remote: Option<String>,
}

/// Open changeset summary for the settings screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangesetBrief {
    /// Changeset id.
    pub id: ChangesetId,
    /// Proposal reason.
    pub reason: String,
    /// Who proposed the batch.
    pub author: ChangeAuthor,
    /// When the changeset was created.
    pub created_at: OffsetDateTime,
    /// Items currently Applied.
    pub applied: u32,
    /// Items still Pending.
    pub pending: u32,
    /// Items currently Failed.
    pub failed: u32,
}

/// Settings snapshot. A field is `Some` only when that section was requested.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSettingsView {
    /// Role models.
    pub roles: Option<Vec<RoleModelView>>,
    /// Autonomy policy, state and budget use.
    pub autonomy: Option<AutonomySnapshot>,
    /// Active and proposed rule counts.
    pub rules: Option<RuleCounts>,
    /// Secret names.
    pub secrets: Option<Vec<SecretNameView>>,
    /// Repositories.
    pub repos: Option<Vec<RepoView>>,
    /// Open changesets, newest first.
    pub open_changesets: Option<Vec<ChangesetBrief>>,
}

/// Settings that apply to one agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MySettings {
    /// Agent role, when the agent exists.
    pub role: Option<RoleName>,
    /// Effective model for that role.
    pub model: Option<ModelChoice>,
    /// Titles of active rules that apply, most specific first.
    pub rules: Vec<String>,
    /// Secret names visible to the agent's repo.
    pub secrets: Vec<SecretNameView>,
}
