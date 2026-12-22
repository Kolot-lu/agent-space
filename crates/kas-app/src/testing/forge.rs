//! Scripted [`ForgeClient`] for tests.

use crate::ports::{
    ForgeAccount, ForgeCi, ForgeIssue, ForgePr, ForgeThread, MergeResult, NewPullRequest,
};
use crate::testing::forge_samples::{sample_ci, sample_issue, sample_pr, sample_thread};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use std::collections::HashMap;
use std::sync::Mutex;

/// In-memory forge with scripted responses and recorded calls.
#[derive(Default)]
pub struct FakeForge {
    pub(super) state: Mutex<FakeForgeState>,
}

#[derive(Default)]
pub(super) struct FakeForgeState {
    pub(super) account: Option<ForgeAccount>,
    pub(super) issues: Vec<ForgeIssue>,
    pub(super) prs: HashMap<u64, ForgePr>,
    pub(super) threads: HashMap<u64, Vec<ForgeThread>>,
    pub(super) ci: HashMap<String, ForgeCi>,
    pub(super) logs: HashMap<String, String>,
    pub(super) merge: Option<MergeResult>,
    pub(super) error: Option<AppError>,
    pub(super) failing: Option<(u32, AppError)>,
    pub(super) resolved: Vec<String>,
    pub(super) created: Vec<NewPullRequest>,
    pub(super) calls: Vec<String>,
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

    /// The next `count` calls fail with `error`.
    pub fn fail_times(&self, count: u32, error: AppError) {
        lock(&self.state).failing = Some((count, error));
    }

    /// Adds an open issue returned by [`crate::ports::ForgeClient::list_issues`].
    pub fn add_issue(&self, issue: ForgeIssue) {
        lock(&self.state).issues.push(issue);
    }

    /// Removes the issue with `number` (closed on the forge).
    pub fn remove_issue(&self, number: u64) {
        lock(&self.state)
            .issues
            .retain(|item| item.number != number);
    }

    /// Replaces the pull request stored under its number.
    pub fn set_pr(&self, pr: ForgePr) {
        lock(&self.state).prs.insert(pr.number, pr);
    }

    /// The pull request stored under `number`.
    #[must_use]
    pub fn pr(&self, number: u64) -> Option<ForgePr> {
        lock(&self.state).prs.get(&number).cloned()
    }

    /// Replaces the review threads of pull request `number`.
    pub fn set_threads(&self, number: u64, threads: Vec<ForgeThread>) {
        lock(&self.state).threads.insert(number, threads);
    }

    /// Sets the log text served for a check reference id.
    pub fn set_log(&self, check: impl Into<String>, text: impl Into<String>) {
        lock(&self.state).logs.insert(check.into(), text.into());
    }

    /// Pull requests opened through [`crate::ports::ForgeClient::create_pr`].
    #[must_use]
    pub fn created(&self) -> Vec<NewPullRequest> {
        lock(&self.state).created.clone()
    }

    /// Thread ids resolved through [`crate::ports::ForgeClient::reply_and_resolve`].
    #[must_use]
    pub fn resolved(&self) -> Vec<String> {
        lock(&self.state).resolved.clone()
    }

    /// Every call made so far, as `name` or `name:argument` text.
    #[must_use]
    pub fn calls(&self) -> Vec<String> {
        lock(&self.state).calls.clone()
    }

    /// How many calls started with `name`.
    #[must_use]
    pub fn count(&self, name: &str) -> usize {
        lock(&self.state)
            .calls
            .iter()
            .filter(|call| call.split(':').next() == Some(name))
            .count()
    }

    pub(super) fn log(&self, entry: String) {
        lock(&self.state).calls.push(entry);
    }

    /// Overrides the merge outcome.
    pub fn set_merge(&self, result: MergeResult) {
        lock(&self.state).merge = Some(result);
    }

    /// Overrides CI for `sha`.
    pub fn set_ci(&self, sha: impl Into<String>, ci: ForgeCi) {
        lock(&self.state).ci.insert(sha.into(), ci);
    }

    pub(super) fn take_error(state: &mut FakeForgeState) -> AppResult<()> {
        if let Some(error) = state.error.take() {
            return Err(error);
        }
        if let Some((left, error)) = state.failing.take() {
            if left > 1 {
                state.failing = Some((left - 1, error.clone()));
            }
            return Err(error);
        }
        Ok(())
    }
}
