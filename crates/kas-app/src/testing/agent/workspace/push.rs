//! Scripted [`crate::ports::Workspace::push_branch`] results and recorded calls.

use super::FakeWorkspace;
use crate::AppResult;
use crate::ports::{PushAuth, PushOutcome};
use crate::testing::util::lock;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// One recorded push. The token itself is never kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushCall {
    /// Worktree the push ran from.
    pub worktree: PathBuf,
    /// Branch that was pushed.
    pub branch: String,
    /// Remote URL passed by the caller.
    pub remote: String,
    /// Account name of the auth, when auth was supplied.
    pub username: Option<String>,
}

/// Queue of outcomes plus the call log.
#[derive(Default)]
pub(super) struct PushScript {
    outcomes: Mutex<VecDeque<AppResult<PushOutcome>>>,
    calls: Mutex<Vec<PushCall>>,
}

impl PushScript {
    pub(super) fn record(
        &self,
        worktree: &Path,
        branch: &str,
        remote: &str,
        auth: Option<&PushAuth>,
    ) -> AppResult<PushOutcome> {
        lock(&self.calls).push(PushCall {
            worktree: worktree.to_path_buf(),
            branch: branch.to_owned(),
            remote: remote.to_owned(),
            username: auth.map(|item| item.username.clone()),
        });
        lock(&self.outcomes).pop_front().unwrap_or_else(|| {
            Ok(PushOutcome::Pushed {
                sha: "pushed-sha".into(),
            })
        })
    }
}

impl FakeWorkspace {
    /// Queues the next [`crate::ports::Workspace::push_branch`] result (default: pushed).
    pub fn push_push_outcome(&self, result: AppResult<PushOutcome>) {
        lock(&self.pushes.outcomes).push_back(result);
    }

    /// Calls made to [`crate::ports::Workspace::push_branch`].
    #[must_use]
    pub fn push_calls(&self) -> Vec<PushCall> {
        lock(&self.pushes.calls).clone()
    }
}
