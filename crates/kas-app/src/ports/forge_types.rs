//! Value types exchanged through the forge ports.

use kas_domain::{CiState, ForgeKind, PrState, SecretValue};
use time::OffsetDateTime;
use url::Url;

/// Per-call credentials. Never stored or logged.
#[derive(Clone)]
pub struct ForgeAuth {
    /// GitHub or GitLab.
    pub kind: ForgeKind,
    /// HTTPS API base of the connection.
    pub api_base: Url,
    /// Access token for this call only.
    pub token: SecretValue,
}

impl std::fmt::Debug for ForgeAuth {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ForgeAuth")
            .field("kind", &self.kind)
            .field("api_base", &self.api_base)
            .field("token", &self.token)
            .finish()
    }
}

/// Account returned by [`super::ForgeClient::verify`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgeAccount {
    /// Login or username.
    pub login: String,
    /// Token scopes reported by the forge.
    pub scopes: Vec<String>,
}

/// Open issue listed for import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgeIssue {
    /// Issue number (GitLab iid).
    pub number: u64,
    /// Issue title.
    pub title: String,
    /// Issue body.
    pub body: String,
    /// Label names.
    pub labels: Vec<String>,
    /// Open or closed.
    pub state: PrState,
    /// Browser URL.
    pub url: String,
    /// Last update on the forge.
    pub updated_at: OffsetDateTime,
}

/// Payload for [`super::ForgeClient::create_pr`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPullRequest {
    /// Pull-request title.
    pub title: String,
    /// Pull-request body.
    pub body: String,
    /// Head branch.
    pub head: String,
    /// Base branch.
    pub base: String,
}

/// Pull request (GitLab merge request) snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgePr {
    /// Number (GitLab iid).
    pub number: u64,
    /// Browser URL.
    pub url: String,
    /// Open, merged or closed.
    pub state: PrState,
    /// Head commit SHA.
    pub head_sha: String,
    /// Head branch name.
    pub head_branch: String,
    /// Whether the forge currently allows a merge.
    pub mergeable: Option<bool>,
    /// Whether the pull request is already merged.
    pub merged: bool,
}

/// Review thread on a pull request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgeThread {
    /// Forge thread identifier.
    pub id: String,
    /// Whether the thread is resolved.
    pub resolved: bool,
    /// File path, when the thread is inline.
    pub path: Option<String>,
    /// Line number, when the thread is inline.
    pub line: Option<u64>,
    /// First comment body.
    pub body: String,
    /// First comment author.
    pub author: String,
    /// Browser URL of the thread.
    pub url: String,
}

/// Combined CI for one commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgeCi {
    /// Aggregated state.
    pub state: CiState,
    /// Individual checks with log references.
    pub checks: Vec<ForgeCheck>,
}

/// One CI check or job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgeCheck {
    /// Check or job name.
    pub name: String,
    /// Browser URL, when known.
    pub url: Option<String>,
    /// Identifier used to fetch a log tail.
    pub log_ref: ForgeCheckRef,
}

/// Opaque check / job reference for [`super::ForgeClient::ci_log_tail`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgeCheckRef {
    /// Forge-specific id (check-run id or job id).
    pub id: String,
}

/// Outcome of [`super::ForgeClient::merge_pr`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeResult {
    /// Merge commit created.
    Merged {
        /// Resulting merge commit SHA.
        sha: String,
    },
    /// The forge refused the merge.
    NotMergeable {
        /// Human-readable reason.
        reason: String,
    },
    /// Head SHA no longer matches `expected_head`.
    HeadChanged,
}
