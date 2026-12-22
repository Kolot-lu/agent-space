//! Persisted link between a task and a forge issue, pull request, thread or CI run.

use crate::{DomainError, ForgeLinkId, ProjectId, RepoId, TaskId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// What a [`ForgeLink`] tracks on the forge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ForgeLinkKind {
    /// Task imported from (or closing) an issue.
    Issue,
    /// Pull request opened for a task checkout.
    PullRequest {
        /// Agent branch of the pull request.
        branch: String,
        /// Head commit SHA last seen on the forge.
        head_sha: String,
    },
    /// Review thread behind a fix task.
    Thread {
        /// Pull request number (GitLab iid).
        pr: u64,
        /// Forge thread identifier.
        thread_id: String,
    },
    /// Failed CI behind a fix task.
    CiFailure {
        /// Pull request number (GitLab iid).
        pr: u64,
        /// Head commit SHA that failed.
        head_sha: String,
    },
}

impl ForgeLinkKind {
    /// Stable lowercase tag, used as a store index column.
    #[must_use]
    pub const fn tag(&self) -> &'static str {
        match self {
            Self::Issue => "issue",
            Self::PullRequest { .. } => "pull_request",
            Self::Thread { .. } => "thread",
            Self::CiFailure { .. } => "ci_failure",
        }
    }
}

/// Issue or pull-request state. Issues reuse Open and Closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrState {
    /// Still open on the forge.
    Open,
    /// Merged (pull requests only).
    Merged,
    /// Closed without merging, or a closed issue.
    Closed,
}

/// Combined CI state for a pull-request head.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CiState {
    /// No checks reported.
    None,
    /// At least one check is still running.
    Pending,
    /// Every reported check succeeded.
    Success,
    /// One or more checks failed.
    Failure {
        /// Names of the failing checks.
        checks: Vec<String>,
    },
}

/// Fields needed to create a [`ForgeLink`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewForgeLink {
    /// Stable link id.
    pub id: ForgeLinkId,
    /// Owning project.
    pub project: ProjectId,
    /// Task this link belongs to.
    pub task: TaskId,
    /// Repository of the issue or pull request.
    pub repo: RepoId,
    /// What the link tracks.
    pub kind: ForgeLinkKind,
    /// Issue or pull-request number (GitLab iid).
    pub number: u64,
    /// Browser URL of the issue or pull request.
    pub url: String,
    /// Current forge state.
    pub state: PrState,
    /// Combined CI state.
    pub ci: CiState,
    /// Why the daemon cannot proceed, if blocked.
    pub blocked: Option<String>,
    /// Last successful poll.
    pub synced_at: OffsetDateTime,
    /// Incremental polling marker.
    pub cursor: Option<String>,
}

/// Stored fields used to rebuild a [`ForgeLink`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreForgeLink {
    /// Same payload as a new link; the store always restores.
    pub inner: NewForgeLink,
}

/// Task ↔ forge mapping persisted for polling and approve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeLink {
    id: ForgeLinkId,
    project: ProjectId,
    task: TaskId,
    repo: RepoId,
    kind: ForgeLinkKind,
    number: u64,
    url: String,
    state: PrState,
    ci: CiState,
    blocked: Option<String>,
    synced_at: OffsetDateTime,
    cursor: Option<String>,
}

impl ForgeLink {
    /// Builds a link after validating kind, URL and optional blocked text.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when required strings fail validation.
    pub fn new(params: NewForgeLink) -> Result<Self, DomainError> {
        Self::restore(RestoreForgeLink { inner: params })
    }

    /// Rebuilds a link from stored fields.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when stored strings fail validation.
    pub fn restore(params: RestoreForgeLink) -> Result<Self, DomainError> {
        let inner = params.inner;
        let kind = validate_kind(inner.kind)?;
        let url = take_text(&inner.url, "url")?;
        let blocked = take_optional(inner.blocked, "blocked")?;
        let cursor = take_optional(inner.cursor, "cursor")?;
        if inner.number == 0 {
            return Err(DomainError::Invalid {
                field: "number",
                reason: "must be greater than zero",
            });
        }
        Ok(Self {
            id: inner.id,
            project: inner.project,
            task: inner.task,
            repo: inner.repo,
            kind,
            number: inner.number,
            url,
            state: inner.state,
            ci: inner.ci,
            blocked,
            synced_at: inner.synced_at,
            cursor,
        })
    }

    /// Link identifier.
    #[must_use]
    pub const fn id(&self) -> ForgeLinkId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub const fn project(&self) -> ProjectId {
        self.project
    }

    /// Task this link belongs to.
    #[must_use]
    pub const fn task(&self) -> TaskId {
        self.task
    }

    /// Repository of the issue or pull request.
    #[must_use]
    pub const fn repo(&self) -> RepoId {
        self.repo
    }

    /// What the link tracks.
    #[must_use]
    pub fn kind(&self) -> &ForgeLinkKind {
        &self.kind
    }

    /// Issue or pull-request number.
    #[must_use]
    pub const fn number(&self) -> u64 {
        self.number
    }

    /// Browser URL.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Current forge state.
    #[must_use]
    pub const fn state(&self) -> PrState {
        self.state
    }

    /// Combined CI state.
    #[must_use]
    pub fn ci(&self) -> &CiState {
        &self.ci
    }

    /// Blocked reason, if any.
    #[must_use]
    pub fn blocked(&self) -> Option<&str> {
        self.blocked.as_deref()
    }

    /// Last successful poll.
    #[must_use]
    pub const fn synced_at(&self) -> OffsetDateTime {
        self.synced_at
    }

    /// Incremental polling marker.
    #[must_use]
    pub fn cursor(&self) -> Option<&str> {
        self.cursor.as_deref()
    }
}

fn validate_kind(kind: ForgeLinkKind) -> Result<ForgeLinkKind, DomainError> {
    match kind {
        ForgeLinkKind::Issue => Ok(ForgeLinkKind::Issue),
        ForgeLinkKind::PullRequest { branch, head_sha } => Ok(ForgeLinkKind::PullRequest {
            branch: take_text(&branch, "branch")?,
            head_sha: take_text(&head_sha, "head_sha")?,
        }),
        ForgeLinkKind::Thread { pr, thread_id } => {
            if pr == 0 {
                return Err(DomainError::Invalid {
                    field: "pr",
                    reason: "must be greater than zero",
                });
            }
            Ok(ForgeLinkKind::Thread {
                pr,
                thread_id: take_text(&thread_id, "thread_id")?,
            })
        }
        ForgeLinkKind::CiFailure { pr, head_sha } => {
            if pr == 0 {
                return Err(DomainError::Invalid {
                    field: "pr",
                    reason: "must be greater than zero",
                });
            }
            Ok(ForgeLinkKind::CiFailure {
                pr,
                head_sha: take_text(&head_sha, "head_sha")?,
            })
        }
    }
}

fn take_text(value: &str, field: &'static str) -> Result<String, DomainError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Invalid {
            field,
            reason: "must not be empty",
        });
    }
    Ok(trimmed.to_owned())
}

fn take_optional(
    value: Option<String>,
    field: &'static str,
) -> Result<Option<String>, DomainError> {
    match value {
        None => Ok(None),
        Some(text) => Ok(Some(take_text(&text, field)?)),
    }
}
