//! Scripted [`ForgeClient`] for tests.

use crate::ports::{
    ForgeAccount, ForgeAuth, ForgeCheckRef, ForgeCi, ForgeClient, ForgeIssue, ForgePr, ForgeThread,
    MergeResult, NewPullRequest,
};
use crate::testing::forge_samples::{cap_tail, sample_ci, sample_issue, sample_pr, sample_thread};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{CiState, ForgeSlug};
use std::collections::HashMap;
use std::sync::Mutex;
use time::OffsetDateTime;

/// In-memory forge with scripted responses and recorded calls.
#[derive(Default)]
pub struct FakeForge {
    state: Mutex<FakeForgeState>,
}

#[derive(Default)]
struct FakeForgeState {
    account: Option<ForgeAccount>,
    issues: Vec<ForgeIssue>,
    prs: HashMap<u64, ForgePr>,
    threads: HashMap<u64, Vec<ForgeThread>>,
    ci: HashMap<String, ForgeCi>,
    logs: HashMap<String, String>,
    merge: Option<MergeResult>,
    error: Option<AppError>,
    resolved: Vec<String>,
    created: Vec<NewPullRequest>,
}

impl FakeForge {
    /// Empty fake; [`Self::seed_suite`] fills the shared client-suite data.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads the fixtures expected by the generic client suite.
    pub fn seed_suite(&self) {
        let mut state = lock(&self.state);
        state.account = Some(ForgeAccount {
            login: "octo-user".into(),
            scopes: vec!["repo".into()],
        });
        state.issues = vec![sample_issue(7, "labelled")];
        state.prs.insert(3, sample_pr(3, "abc123", false));
        state.threads.insert(
            3,
            vec![
                sample_thread("t-open", false, "please fix"),
                sample_thread("t-done", true, "already done"),
            ],
        );
        state.ci.insert("abc123".into(), sample_ci());
        state
            .logs
            .insert("job-1".into(), "line-one\nline-two\n".into());
        state.merge = Some(MergeResult::Merged {
            sha: "merge99".into(),
        });
        state.error = None;
    }

    /// Next call fails with `error`.
    pub fn fail_next(&self, error: AppError) {
        lock(&self.state).error = Some(error);
    }

    /// Overrides the merge outcome.
    pub fn set_merge(&self, result: MergeResult) {
        lock(&self.state).merge = Some(result);
    }

    /// Overrides CI for `sha`.
    pub fn set_ci(&self, sha: impl Into<String>, ci: ForgeCi) {
        lock(&self.state).ci.insert(sha.into(), ci);
    }

    fn take_error(state: &mut FakeForgeState) -> AppResult<()> {
        if let Some(error) = state.error.take() {
            return Err(error);
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl ForgeClient for FakeForge {
    async fn verify(&self, conn: &ForgeAuth) -> AppResult<ForgeAccount> {
        let mut state = lock(&self.state);
        Self::take_error(&mut state)?;
        if conn.token.expose() == "bad-token" {
            return Err(AppError::Validation("token is invalid or expired".into()));
        }
        if conn.token.expose() == "scope-token" {
            return Err(AppError::Validation("token lacks repo scope".into()));
        }
        if conn.token.expose() == "rate-token" {
            return Err(AppError::Busy("retry after 12s".into()));
        }
        state
            .account
            .clone()
            .ok_or_else(|| AppError::Validation("forge is not seeded".into()))
    }

    async fn list_issues(
        &self,
        conn: &ForgeAuth,
        _slug: &ForgeSlug,
        label: &str,
        since: Option<OffsetDateTime>,
    ) -> AppResult<Vec<ForgeIssue>> {
        self.verify(conn).await?;
        let state = lock(&self.state);
        Ok(state
            .issues
            .iter()
            .filter(|issue| issue.labels.iter().any(|item| item == label))
            .filter(|issue| since.is_none_or(|at| issue.updated_at >= at))
            .cloned()
            .collect())
    }

    async fn close_issue(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
        _comment: &str,
    ) -> AppResult<()> {
        self.verify(conn).await?;
        let _ = (slug, number);
        Ok(())
    }

    async fn create_pr(
        &self,
        conn: &ForgeAuth,
        _slug: &ForgeSlug,
        pr: &NewPullRequest,
    ) -> AppResult<ForgePr> {
        self.verify(conn).await?;
        let mut state = lock(&self.state);
        state.created.push(pr.clone());
        let created = sample_pr(8, "def456", false);
        state.prs.insert(created.number, created.clone());
        Ok(created)
    }

    async fn get_pr(&self, conn: &ForgeAuth, _slug: &ForgeSlug, number: u64) -> AppResult<ForgePr> {
        self.verify(conn).await?;
        lock(&self.state)
            .prs
            .get(&number)
            .cloned()
            .ok_or_else(|| AppError::NotFound {
                entity: "pull_request",
                id: number.to_string(),
            })
    }

    async fn list_threads(
        &self,
        conn: &ForgeAuth,
        _slug: &ForgeSlug,
        number: u64,
    ) -> AppResult<Vec<ForgeThread>> {
        self.verify(conn).await?;
        Ok(lock(&self.state)
            .threads
            .get(&number)
            .cloned()
            .unwrap_or_default())
    }

    async fn reply_and_resolve(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
        thread: &str,
        _body: &str,
    ) -> AppResult<()> {
        self.verify(conn).await?;
        let _ = (slug, number);
        let mut state = lock(&self.state);
        state.resolved.push(thread.to_owned());
        if let Some(threads) = state.threads.get_mut(&number) {
            for item in threads {
                if item.id == thread {
                    item.resolved = true;
                }
            }
        }
        Ok(())
    }

    async fn ci_status(
        &self,
        conn: &ForgeAuth,
        _slug: &ForgeSlug,
        sha: &str,
    ) -> AppResult<ForgeCi> {
        self.verify(conn).await?;
        Ok(lock(&self.state).ci.get(sha).cloned().unwrap_or(ForgeCi {
            state: CiState::None,
            checks: Vec::new(),
        }))
    }

    async fn ci_log_tail(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        check: &ForgeCheckRef,
        max_bytes: usize,
    ) -> AppResult<Option<String>> {
        self.verify(conn).await?;
        let _ = slug;
        Ok(lock(&self.state)
            .logs
            .get(&check.id)
            .map(|text| cap_tail(text, max_bytes)))
    }

    async fn merge_pr(
        &self,
        conn: &ForgeAuth,
        slug: &ForgeSlug,
        number: u64,
        expected_head: &str,
    ) -> AppResult<MergeResult> {
        self.verify(conn).await?;
        let pr = self.get_pr(conn, slug, number).await?;
        if pr.head_sha != expected_head {
            return Ok(MergeResult::HeadChanged);
        }
        Ok(lock(&self.state)
            .merge
            .clone()
            .unwrap_or(MergeResult::NotMergeable {
                reason: "not mergeable".into(),
            }))
    }

    async fn delete_branch(
        &self,
        conn: &ForgeAuth,
        _slug: &ForgeSlug,
        _branch: &str,
    ) -> AppResult<()> {
        self.verify(conn).await?;
        Ok(())
    }
}
