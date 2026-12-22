//! GitHub / GitLab integration DTOs on the wire.

use crate::ids::{ForgeLinkId, ProjectId, RepoId, SecretId, TaskId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Supported forge hosts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ForgeKindDto {
    /// GitHub.com or GitHub Enterprise.
    GitHub,
    /// GitLab.com or a self-hosted GitLab.
    GitLab,
}

/// A project's forge connection. The token is only ever the id of a project secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ForgeConnectionDto {
    /// Forge host kind.
    pub kind: ForgeKindDto,
    /// HTTPS API base URL.
    pub api_base: String,
    /// Project secret holding the access token.
    pub token: SecretId,
    /// Login or organisation, filled once the token was verified.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub account: Option<String>,
}

/// Explicit repository → forge path override.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ForgeRepoMapDto {
    /// Repository id.
    pub repo: RepoId,
    /// Forge path: `owner/name`, or the full GitLab namespace path.
    pub slug: String,
}

/// Per-project forge settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ForgeSettingsDto {
    /// Active connection, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub connection: Option<ForgeConnectionDto>,
    /// Explicit repository overrides; parsed remotes fill the rest.
    pub repos: Vec<ForgeRepoMapDto>,
    /// Issue label that imports issues as tasks; absent turns import off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub import_label: Option<String>,
    /// Approve opens a pull request for mapped repositories.
    pub pr_on_approve: bool,
    /// Unresolved review threads become fix tasks.
    pub comments_to_fix_tasks: bool,
    /// Switches that apply when a pull request merges.
    pub merge: ForgeMergeOptionsDto,
}

/// Switches that apply when a pull request merges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ForgeMergeOptionsDto {
    /// Merge waits for green CI.
    pub require_ci_green: bool,
    /// The agent branch is deleted on the forge after merge.
    pub delete_branch_after_merge: bool,
}

/// Where a repository's forge path comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ForgeMappedFrom {
    /// Parsed from the repository's git remote.
    Remote,
    /// Set by the user.
    Override,
}

/// One project repository with its forge mapping.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ForgeRepoDto {
    /// Repository id.
    pub repo: RepoId,
    /// Repository display name.
    pub repo_name: String,
    /// Forge path, absent when the repository does not map to the connected host.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub slug: Option<String>,
    /// Where [`Self::slug`] comes from; absent together with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mapped_from: Option<ForgeMappedFrom>,
}

/// What a forge link tracks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ForgeLinkKindDto {
    /// Task imported from (or closing) an issue.
    Issue,
    /// Pull request opened for a task checkout.
    PullRequest {
        /// Agent branch of the pull request.
        branch: String,
        /// Head commit last seen on the forge.
        head_sha: String,
    },
    /// Review thread behind a fix task.
    Thread {
        /// Pull request number.
        pr: u64,
        /// Forge thread identifier.
        thread_id: String,
    },
    /// Failed CI behind a fix task.
    CiFailure {
        /// Pull request number.
        pr: u64,
        /// Head commit that failed.
        head_sha: String,
    },
}

/// Issue or pull-request state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ForgePrState {
    /// Still open on the forge.
    Open,
    /// Merged.
    Merged,
    /// Closed without merging.
    Closed,
}

/// Combined CI state of a pull-request head.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ForgeCiDto {
    /// No checks reported.
    None,
    /// At least one check is running.
    Pending,
    /// Every check succeeded.
    Success,
    /// One or more checks failed.
    Failure {
        /// Names of the failing checks.
        checks: Vec<String>,
    },
}

/// A task's link to a forge issue, pull request, thread or CI failure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ForgeLinkDto {
    /// Link id.
    pub id: ForgeLinkId,
    /// Owning project.
    pub project: ProjectId,
    /// Task the link belongs to.
    pub task: TaskId,
    /// Repository of the issue or pull request.
    pub repo: RepoId,
    /// What the link tracks.
    pub kind: ForgeLinkKindDto,
    /// Issue or pull-request number (GitLab iid).
    pub number: u64,
    /// Browser URL.
    pub url: String,
    /// Forge state.
    pub state: ForgePrState,
    /// Combined CI state.
    pub ci: ForgeCiDto,
    /// Why KAS cannot proceed, if it cannot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub blocked: Option<String>,
    /// Last successful poll.
    pub synced_at: UnixMillis,
}

/// Everything the Integrations screen shows for one project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ForgeViewDto {
    /// Stored settings.
    pub settings: ForgeSettingsDto,
    /// Every project repository with its mapping.
    pub repos: Vec<ForgeRepoDto>,
    /// Links of the project, oldest first.
    pub links: Vec<ForgeLinkDto>,
}

/// Token owner and scopes reported by the forge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ForgeAccountDto {
    /// Login or username.
    pub login: String,
    /// Scopes of the token.
    pub scopes: Vec<String>,
}
