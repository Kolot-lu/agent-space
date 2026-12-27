//! Rejecting connector/workspace doubles for tests that never launch agents.

use crate::ports::{
    AdvanceOutcome, AgentConnector, AgentSession, BranchReview, CandidateOutcome, Checkpoint,
    CheckpointList, EventSink, FileChange, LaunchSpec, MergeOutcome, ModelOption, ProviderHealth,
    ProviderInfo, SyncOutcome, Workspace,
};
use crate::{AppError, AppResult};
use kas_domain::{AgentName, ProviderId};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Connector that always fails `start` and reports not installed.
#[derive(Debug, Default)]
pub struct RejectingConnector;

#[async_trait::async_trait]
impl AgentConnector for RejectingConnector {
    async fn start(
        &self,
        _spec: LaunchSpec,
        _sink: Arc<dyn EventSink>,
    ) -> AppResult<Arc<dyn AgentSession>> {
        Err(AppError::Provider("stub".into()))
    }

    async fn check(&self, provider: &ProviderId) -> ProviderHealth {
        ProviderHealth {
            provider: provider.clone(),
            installed: false,
            version: None,
            logged_in: None,
            problems: Vec::new(),
            fix_hint: None,
        }
    }

    fn providers(&self) -> Vec<ProviderInfo> {
        Vec::new()
    }

    fn models(&self, provider: &ProviderId) -> AppResult<Vec<ModelOption>> {
        Err(AppError::NotFound {
            entity: "provider",
            id: provider.as_str().to_owned(),
        })
    }
}

/// Workspace that always fails worktree creation.
#[derive(Debug, Default)]
pub struct RejectingWorkspace;

#[async_trait::async_trait]
impl Workspace for RejectingWorkspace {
    async fn create_worktree(
        &self,
        _zone: &Path,
        _agent: &AgentName,
        _repo: &Path,
    ) -> AppResult<PathBuf> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn create_worktree_on(
        &self,
        _zone: &Path,
        _agent: &AgentName,
        _repo: &Path,
        _branch: &str,
        _base: &str,
    ) -> AppResult<PathBuf> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn create_snapshot(
        &self,
        _zone: &Path,
        _agent: &AgentName,
        _repo: &Path,
        _branch: &str,
    ) -> AppResult<crate::ports::SnapshotCheckout> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn agent_name_taken(
        &self,
        _zone: &Path,
        _agent: &AgentName,
        _repos: &[PathBuf],
    ) -> AppResult<bool> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn unsaved_work(
        &self,
        _checkout: &Path,
        _default_branch: Option<&str>,
    ) -> AppResult<crate::ports::UnsavedWork> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn sync_worktree(&self, _worktree: &Path, _target: &str) -> AppResult<SyncOutcome> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn remove_worktree(
        &self,
        _zone: &Path,
        _worktree: &Path,
    ) -> AppResult<crate::ports::WorktreeRemoval> {
        Ok(crate::ports::WorktreeRemoval::Removed)
    }

    async fn create_first_commit(&self, _repo: &Path) -> AppResult<()> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn branch_review(
        &self,
        _repo: &Path,
        _worktree: &Path,
        _target: &str,
    ) -> AppResult<BranchReview> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn merge_branch(
        &self,
        _repo: &Path,
        _worktree: &Path,
        _target: &str,
        _message: &str,
    ) -> AppResult<MergeOutcome> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn record_hand_in(
        &self,
        _worktree: &Path,
        _message: &str,
    ) -> AppResult<crate::ports::HandInHead> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn keep_commit(&self, _repo: &Path, _task: &str, _commit: &str) -> AppResult<()> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn release_commit(&self, _repo: &Path, _task: &str) -> AppResult<()> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn commit_exists(&self, _repo: &Path, _commit: &str) -> AppResult<bool> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn is_ancestor(&self, _repo: &Path, _commit: &str, _rev: &str) -> AppResult<bool> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn commit_review(
        &self,
        _repo: &Path,
        _branch: &str,
        _target: &str,
        _commit: &str,
    ) -> AppResult<BranchReview> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn merge_commit(
        &self,
        _repo: &Path,
        _commit: &str,
        _target: &str,
        _message: &str,
    ) -> AppResult<MergeOutcome> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn candidate_commit(
        &self,
        _repo: &Path,
        _commit: &str,
        _target: &str,
        _message: &str,
    ) -> AppResult<crate::ports::CandidateOutcome> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn push_commit(
        &self,
        _repo: &Path,
        _commit: &str,
        _branch: &str,
        _remote: &str,
        _auth: Option<&crate::ports::PushAuth>,
    ) -> AppResult<crate::ports::PushOutcome> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn target_dirty(&self, _repo: &Path, _target: &str) -> AppResult<Vec<String>> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn create_checkpoint(
        &self,
        _worktree: &Path,
        _task: &str,
        _label: &str,
        _number: Option<u32>,
    ) -> AppResult<Checkpoint> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn list_checkpoints(&self, _worktree: &Path, _task: &str) -> AppResult<CheckpointList> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn checkpoint_diff(
        &self,
        _worktree: &Path,
        _task: &str,
        _number: u32,
    ) -> AppResult<Vec<FileChange>> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn restore_checkpoint(
        &self,
        _worktree: &Path,
        _task: &str,
        _number: u32,
    ) -> AppResult<()> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn checkpoint_tasks(&self, _repo: &Path) -> AppResult<Vec<(String, i64)>> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn delete_checkpoints(
        &self,
        _repo: &Path,
        _task: &str,
        _keep_newest: u32,
    ) -> AppResult<u32> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn changed_paths(&self, _worktree: &Path, _base: &str) -> AppResult<Vec<String>> {
        Err(AppError::Runtime("stub".into()))
    }

    async fn merge_candidate(
        &self,
        _repo: &Path,
        _worktree: &Path,
        _target: &str,
        _message: &str,
    ) -> AppResult<CandidateOutcome> {
        Ok(CandidateOutcome::NothingToMerge)
    }

    async fn checkout_scratch(
        &self,
        zone: &Path,
        _repo: &Path,
        repo_name: &str,
        _commit: &str,
    ) -> AppResult<PathBuf> {
        Ok(zone.join("merge").join(repo_name))
    }

    async fn advance_target(
        &self,
        _repo: &Path,
        _target: &str,
        _expected: &str,
        _commit: &str,
    ) -> AppResult<AdvanceOutcome> {
        Ok(AdvanceOutcome::Advanced)
    }

    async fn repo_status(&self, _repo: &Path) -> AppResult<crate::ports::RepoGitStatus> {
        Ok(crate::ports::RepoGitStatus {
            dirty_files: 0,
            ahead: 0,
            behind: 0,
        })
    }

    async fn push_branch(
        &self,
        _repo: &Path,
        _worktree: &Path,
        _branch: &str,
        _remote: &str,
        _auth: Option<&crate::ports::PushAuth>,
    ) -> AppResult<crate::ports::PushOutcome> {
        Err(AppError::Runtime("workspace disabled".into()))
    }
}
