//! [`ForgeClient`] implementation of the scripted fake: every call is recorded, then answered
//! from the scripted state.

use super::forge::FakeForge;
use crate::ports::{
    ForgeAccount, ForgeAuth, ForgeCheckRef, ForgeCi, ForgeClient, ForgeIssue, ForgePr, ForgeThread,
    MergeResult, NewPullRequest,
};
use crate::testing::forge_samples::{cap_tail, sample_pr};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{CiState, ForgeSlug};
use time::OffsetDateTime;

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
        self.log("list_issues".into());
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
        self.log(format!("close_issue:{number}"));
        self.verify(conn).await?;
        let _ = slug;
        lock(&self.state)
            .issues
            .retain(|item| item.number != number);
        Ok(())
    }

    async fn create_pr(
        &self,
        conn: &ForgeAuth,
        _slug: &ForgeSlug,
        pr: &NewPullRequest,
    ) -> AppResult<ForgePr> {
        self.log("create_pr".into());
        self.verify(conn).await?;
        let mut state = lock(&self.state);
        state.created.push(pr.clone());
        let mut created = sample_pr(8, "def456", false);
        created.head_branch.clone_from(&pr.head);
        state.prs.insert(created.number, created.clone());
        Ok(created)
    }

    async fn get_pr(&self, conn: &ForgeAuth, _slug: &ForgeSlug, number: u64) -> AppResult<ForgePr> {
        self.log(format!("get_pr:{number}"));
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
        self.log(format!("list_threads:{number}"));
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
        self.log(format!("resolve:{thread}"));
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
        self.log(format!("ci_status:{sha}"));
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
        self.log(format!("merge_pr:{number}"));
        self.verify(conn).await?;
        let pr = self.get_pr(conn, slug, number).await?;
        if pr.head_sha != expected_head {
            return Ok(MergeResult::HeadChanged);
        }
        let result = lock(&self.state)
            .merge
            .clone()
            .unwrap_or(MergeResult::NotMergeable {
                reason: "not mergeable".into(),
            });
        if matches!(result, MergeResult::Merged { .. })
            && let Some(stored) = lock(&self.state).prs.get_mut(&number)
        {
            stored.state = kas_domain::PrState::Merged;
            stored.merged = true;
        }
        Ok(result)
    }

    async fn delete_branch(
        &self,
        conn: &ForgeAuth,
        _slug: &ForgeSlug,
        branch: &str,
    ) -> AppResult<()> {
        self.log(format!("delete_branch:{branch}"));
        self.verify(conn).await?;
        Ok(())
    }
}
