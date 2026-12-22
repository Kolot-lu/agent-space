//! Forge HTTP client and persistence ports.

use super::forge_types::{
    ForgeAccount, ForgeAuth, ForgeCheckRef, ForgeCi, ForgeIssue, ForgePr, ForgeThread, MergeResult,
    NewPullRequest,
};
use crate::AppResult;
use kas_domain::{ForgeLink, ForgeLinkId, ForgeSlug, ProjectId, RepoId, TaskId};
use time::OffsetDateTime;

/// HTTP client for one forge implementation (GitHub or GitLab).
#[async_trait::async_trait]
pub trait ForgeClient: Send + Sync {
    /// Checks the token and returns login plus scopes.
    ///
    /// # Errors
    /// [`crate::AppError::Validation`] for 401/403, [`crate::AppError::Busy`] on rate limit.
    async fn verify(&self, conn: &ForgeAuth) -> AppResult<ForgeAccount>;

    /// Lists issues with `label`, optionally updated since `since`.
    ///
    /// # Errors
    /// Same mapping as [`Self::verify`].
    async fn list_issues(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        label: &str,
        since: Option<OffsetDateTime>,
    ) -> AppResult<Vec<ForgeIssue>>;

    /// Comments on the issue and closes it.
    ///
    /// # Errors
    /// Same mapping as [`Self::verify`].
    async fn close_issue(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
        comment: &str,
    ) -> AppResult<()>;

    /// Opens a pull request from `head` into `base`.
    ///
    /// # Errors
    /// Same mapping as [`Self::verify`].
    async fn create_pr(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        pr: &NewPullRequest,
    ) -> AppResult<ForgePr>;

    /// Loads pull-request state, head SHA and mergeability.
    ///
    /// # Errors
    /// Same mapping as [`Self::verify`].
    async fn get_pr(&self, conn: &ForgeAuth, slug: &ForgeSlug, number: u64) -> AppResult<ForgePr>;

    /// Lists review threads, resolved and unresolved, with ids.
    ///
    /// # Errors
    /// Same mapping as [`Self::verify`].
    async fn list_threads(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
    ) -> AppResult<Vec<ForgeThread>>;

    /// Replies on a thread and marks it resolved.
    ///
    /// # Errors
    /// Same mapping as [`Self::verify`].
    async fn reply_and_resolve(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
        thread: &str,
        body: &str,
    ) -> AppResult<()>;

    /// Combined check-runs / statuses or the pipeline for `sha`.
    ///
    /// # Errors
    /// Same mapping as [`Self::verify`].
    async fn ci_status(&self, conn: &ForgeAuth, slug: &ForgeSlug, sha: &str) -> AppResult<ForgeCi>;

    /// Last `max_bytes` of a check log, or `None` when no log exists.
    ///
    /// # Errors
    /// Same mapping as [`Self::verify`].
    async fn ci_log_tail(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        check: &ForgeCheckRef,
        max_bytes: usize,
    ) -> AppResult<Option<String>>;

    /// Merges with a merge commit when the head still matches `expected_head`.
    ///
    /// # Errors
    /// Same mapping as [`Self::verify`].
    async fn merge_pr(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
        expected_head: &str,
    ) -> AppResult<MergeResult>;

    /// Deletes `branch` on the forge.
    ///
    /// # Errors
    /// Same mapping as [`Self::verify`].
    async fn delete_branch(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        branch: &str,
    ) -> AppResult<()>;
}

/// Persistence for [`ForgeLink`] rows.
#[async_trait::async_trait]
pub trait ForgeLinkRepo: Send + Sync {
    /// Inserts a new link.
    ///
    /// # Errors
    /// [`crate::AppError::AlreadyExists`] when the id is taken, or storage failures.
    async fn insert(&self, link: &ForgeLink) -> AppResult<()>;

    /// Replaces an existing link.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when the id is missing, or storage failures.
    async fn update(&self, link: &ForgeLink) -> AppResult<()>;

    /// Loads one link; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, id: ForgeLinkId) -> AppResult<Option<ForgeLink>>;

    /// Lists a project's links.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_project(&self, project: ProjectId) -> AppResult<Vec<ForgeLink>>;

    /// Lists a task's links.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_task(&self, task: TaskId) -> AppResult<Vec<ForgeLink>>;

    /// Finds the issue link for a project repo and issue number.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn find_issue(
        &self,
        project: ProjectId,
        repo: RepoId,
        number: u64,
    ) -> AppResult<Option<ForgeLink>>;
}
