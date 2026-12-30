//! [`kas_app::Workspace`] adapter backed by `git worktree`.

mod create;
mod first_commit;
mod leftover;
mod remove;
mod snapshot;
mod sync;

use crate::RuntimeError;
use kas_app::{
    AdvanceOutcome, AppResult, BranchReview, CandidateOutcome, Checkpoint, CheckpointList,
    FileChange, HandInHead, HeldWork, MergeOutcome, MissingCommit, PushAuth, PushOutcome,
    RepoGitStatus, SnapshotCheckout, SyncOutcome, Workspace, WorktreeRemoval,
};
use kas_domain::AgentName;
use std::path::{Path, PathBuf};

/// Creates and removes agent worktrees. New checkouts go under the project zone;
/// `legacy_base` is kept only so existing `<data>/worktrees` paths can still be removed.
pub struct GitWorkspace {
    legacy_base: PathBuf,
}

impl GitWorkspace {
    /// Builds a workspace that still recognises `legacy_base` for removal of old checkouts.
    ///
    /// # Errors
    /// Returns [`RuntimeError`] when `legacy_base` cannot be created.
    pub fn new(legacy_base: PathBuf) -> Result<Self, RuntimeError> {
        std::fs::create_dir_all(&legacy_base).map_err(|source| {
            RuntimeError::io(
                format!("create workspace base {}", legacy_base.display()),
                source,
            )
        })?;
        Ok(Self { legacy_base })
    }

    pub(super) fn zone_worktree_path(
        zone: &Path,
        agent: &AgentName,
        repo: &Path,
    ) -> Result<PathBuf, RuntimeError> {
        let repo_name = repo.file_name().ok_or_else(|| {
            RuntimeError::message(format!("repo path has no name: {}", repo.display()))
        })?;
        Ok(zone.join("worktrees").join(agent.as_str()).join(repo_name))
    }
}

#[async_trait::async_trait]
impl Workspace for GitWorkspace {
    async fn create_worktree(
        &self,
        zone: &Path,
        agent: &AgentName,
        repo: &Path,
    ) -> AppResult<PathBuf> {
        let branch = create::worktree_branch_name(zone, agent);
        let base = match create::default_branch_name(repo).await {
            Ok(name) => name,
            Err(err) => return Err(create::map_create_worktree_error(err)),
        };
        self.create_worktree_on(zone, agent, repo, &branch, &base)
            .await
    }

    async fn create_worktree_on(
        &self,
        zone: &Path,
        agent: &AgentName,
        repo: &Path,
        branch: &str,
        base: &str,
    ) -> AppResult<PathBuf> {
        create::create_worktree_on_inner(zone, agent, repo, branch, base).await
    }

    async fn create_snapshot(
        &self,
        zone: &Path,
        agent: &AgentName,
        repo: &Path,
        branch: &str,
    ) -> AppResult<SnapshotCheckout> {
        snapshot::create_snapshot_inner(zone, agent, repo, branch).await
    }

    async fn sync_worktree(&self, worktree: &Path, target: &str) -> AppResult<SyncOutcome> {
        sync::sync_worktree_inner(worktree, target).await
    }

    async fn remove_worktree(&self, zone: &Path, worktree: &Path) -> AppResult<WorktreeRemoval> {
        match tokio::fs::try_exists(worktree).await {
            Ok(false) => return Ok(WorktreeRemoval::Removed),
            Ok(true) => {}
            Err(err) => {
                return Err(kas_app::AppError::Runtime(format!(
                    "stat worktree {}: {err}",
                    worktree.display()
                )));
            }
        }
        remove::ensure_allowed(zone, &self.legacy_base, worktree).await?;
        remove::remove_worktree_inner(worktree, &[]).await
    }

    async fn create_first_commit(&self, repo: &Path) -> AppResult<()> {
        first_commit::create_first_commit_inner(repo, &[]).await
    }

    async fn branch_review(
        &self,
        repo: &Path,
        worktree: &Path,
        target: &str,
    ) -> AppResult<BranchReview> {
        super::review::branch_review(repo, worktree, target).await
    }

    async fn merge_branch(
        &self,
        repo: &Path,
        worktree: &Path,
        target: &str,
        message: &str,
    ) -> AppResult<MergeOutcome> {
        super::merge::merge_branch(repo, worktree, target, message).await
    }

    async fn record_hand_in(&self, worktree: &Path, message: &str) -> AppResult<HandInHead> {
        super::hand_in::record_hand_in(worktree, message).await
    }

    async fn keep_commit(&self, repo: &Path, task: &str, commit: &str) -> AppResult<()> {
        super::hand_in::keep_commit(repo, task, commit).await
    }

    async fn release_commit(&self, repo: &Path, task: &str) -> AppResult<()> {
        super::hand_in::release_commit(repo, task).await
    }

    async fn commit_exists(&self, repo: &Path, commit: &str) -> AppResult<bool> {
        super::hand_in::commit_exists(repo, commit).await
    }

    async fn agent_name_taken(
        &self,
        zone: &Path,
        agent: &AgentName,
        repos: &[PathBuf],
    ) -> AppResult<bool> {
        create::agent_name_taken(zone, agent, repos).await
    }

    async fn unsaved_work(
        &self,
        checkout: &Path,
        default_branch: Option<&str>,
    ) -> AppResult<kas_app::UnsavedWork> {
        super::unsaved::unsaved_work(checkout, default_branch).await
    }

    async fn is_ancestor(&self, repo: &Path, commit: &str, rev: &str) -> AppResult<bool> {
        super::helpers::is_ancestor(repo, commit, rev, &[]).await
    }

    async fn unseen_head(
        &self,
        repo: &Path,
        branch: &str,
        commit: &str,
        target: &str,
    ) -> AppResult<Option<String>> {
        super::landed::unseen_head(repo, branch, commit, target).await
    }

    async fn lookalikes(
        &self,
        repo: &Path,
        commit: &str,
        target: &str,
    ) -> AppResult<Vec<(String, String)>> {
        super::landed::lookalikes(repo, commit, target).await
    }

    async fn held_work(
        &self,
        repo: &Path,
        base: Option<&str>,
        commit: &str,
        target: &str,
    ) -> AppResult<Option<HeldWork>> {
        super::landed::held_work(repo, base, commit, target).await
    }

    async fn missing_commits(
        &self,
        repo: &Path,
        branch: &str,
        commit: &str,
        target: &str,
    ) -> AppResult<Option<Vec<MissingCommit>>> {
        super::landed::missing_commits(repo, branch, commit, target)
            .await
            .map(Some)
    }

    async fn commit_review(
        &self,
        repo: &Path,
        branch: &str,
        target: &str,
        commit: &str,
    ) -> AppResult<BranchReview> {
        super::hand_in::commit_review(repo, branch, target, commit).await
    }

    async fn merge_commit(
        &self,
        repo: &Path,
        commit: &str,
        target: &str,
        message: &str,
    ) -> AppResult<MergeOutcome> {
        super::hand_in::merge_commit(repo, commit, target, message).await
    }

    async fn candidate_commit(
        &self,
        repo: &Path,
        commit: &str,
        target: &str,
        message: &str,
    ) -> AppResult<CandidateOutcome> {
        super::hand_in::candidate_commit(repo, commit, target, message).await
    }

    async fn push_commit(
        &self,
        repo: &Path,
        commit: &str,
        branch: &str,
        remote: &str,
        auth: Option<&PushAuth>,
    ) -> AppResult<PushOutcome> {
        super::push::push_commit_inner(repo, commit, branch, remote, auth).await
    }

    async fn target_dirty(&self, repo: &Path, target: &str) -> AppResult<Vec<String>> {
        super::merge::target_dirty(repo, target).await
    }

    async fn create_checkpoint(
        &self,
        worktree: &Path,
        task: &str,
        label: &str,
        number: Option<u32>,
    ) -> AppResult<Checkpoint> {
        super::checkpoint::create_checkpoint(worktree, task, label, number).await
    }

    async fn list_checkpoints(&self, worktree: &Path, task: &str) -> AppResult<CheckpointList> {
        super::checkpoint::list_checkpoints(worktree, task).await
    }

    async fn checkpoint_diff(
        &self,
        worktree: &Path,
        task: &str,
        number: u32,
    ) -> AppResult<Vec<FileChange>> {
        super::checkpoint::checkpoint_diff(worktree, task, number).await
    }

    async fn restore_checkpoint(&self, worktree: &Path, task: &str, number: u32) -> AppResult<()> {
        super::checkpoint::restore_checkpoint(worktree, task, number).await
    }

    async fn checkpoint_tasks(&self, repo: &Path) -> AppResult<Vec<(String, i64)>> {
        super::checkpoint::checkpoint_tasks(repo).await
    }

    async fn delete_checkpoints(
        &self,
        repo: &Path,
        task: &str,
        keep_newest: u32,
    ) -> AppResult<u32> {
        super::checkpoint::delete_checkpoints(repo, task, keep_newest).await
    }

    async fn changed_paths(&self, worktree: &Path, base: &str) -> AppResult<Vec<String>> {
        super::changed::changed_paths(worktree, base).await
    }

    async fn head_commit(&self, worktree: &Path) -> AppResult<Option<String>> {
        let out = super::cmd::git(worktree, &["rev-parse", "HEAD"])
            .await
            .map_err(kas_app::AppError::from)?;
        Ok(Some(out.trim().to_owned()).filter(|commit| !commit.is_empty()))
    }

    async fn merge_candidate(
        &self,
        repo: &Path,
        worktree: &Path,
        target: &str,
        message: &str,
    ) -> AppResult<CandidateOutcome> {
        super::merge_queue::merge_candidate(repo, worktree, target, message).await
    }

    async fn checkout_scratch(
        &self,
        zone: &Path,
        repo: &Path,
        repo_name: &str,
        commit: &str,
    ) -> AppResult<PathBuf> {
        super::merge_queue::checkout_scratch(zone, repo, repo_name, commit).await
    }

    async fn advance_target(
        &self,
        repo: &Path,
        target: &str,
        expected: &str,
        commit: &str,
    ) -> AppResult<AdvanceOutcome> {
        super::merge_queue::advance_target(repo, target, expected, commit).await
    }

    async fn repo_status(&self, repo: &Path) -> AppResult<RepoGitStatus> {
        super::repo_status::repo_status(repo).await
    }

    async fn push_branch(
        &self,
        _repo: &Path,
        worktree: &Path,
        branch: &str,
        remote: &str,
        auth: Option<&PushAuth>,
    ) -> AppResult<PushOutcome> {
        super::push::push_branch_inner(worktree, branch, remote, auth).await
    }
}
