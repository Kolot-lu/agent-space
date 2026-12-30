//! [`Workspace`] implementation for [`FakeWorkspace`].

use super::FakeWorkspace;
use crate::ports::{
    AdvanceOutcome, BranchReview, CandidateOutcome, Checkpoint, CheckpointList, FileChange,
    HandInHead, HeldWork, MergeOutcome, MissingCommit, PushAuth, PushOutcome, RepoGitStatus,
    SnapshotCheckout, SyncOutcome, Workspace, WorktreeRemoval,
};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::AgentName;
use std::path::{Path, PathBuf};

#[async_trait::async_trait]
impl Workspace for FakeWorkspace {
    async fn create_worktree(
        &self,
        zone: &Path,
        agent: &AgentName,
        repo: &Path,
    ) -> AppResult<PathBuf> {
        self.create_worktree_on(zone, agent, repo, "kas/fake", "main")
            .await
    }

    async fn create_worktree_on(
        &self,
        zone: &Path,
        agent: &AgentName,
        repo: &Path,
        _branch: &str,
        _base: &str,
    ) -> AppResult<PathBuf> {
        let repo_name = repo
            .file_name()
            .map_or_else(|| "repo".into(), |name| name.to_string_lossy().into_owned());
        let path = zone.join("worktrees").join(agent.as_str()).join(repo_name);
        let _ = std::fs::create_dir_all(&path);
        lock(&self.created).push((zone.to_path_buf(), agent.as_str().to_owned(), path.clone()));
        Ok(path)
    }

    async fn create_snapshot(
        &self,
        zone: &Path,
        agent: &AgentName,
        repo: &Path,
        branch: &str,
    ) -> AppResult<SnapshotCheckout> {
        let name = repo
            .file_name()
            .map_or_else(|| "repo".into(), |name| name.to_string_lossy().into_owned());
        let path = zone
            .join("worktrees")
            .join(agent.as_str())
            .join(format!("{name}.ro"));
        let _ = std::fs::create_dir_all(&path);
        lock(&self.snapshots.calls).push((repo.to_path_buf(), branch.to_owned()));
        let kept_dirty = std::mem::take(&mut *lock(&self.snapshots.dirty));
        Ok(SnapshotCheckout { path, kept_dirty })
    }

    async fn agent_name_taken(
        &self,
        zone: &Path,
        agent: &AgentName,
        _repos: &[PathBuf],
    ) -> AppResult<bool> {
        Ok(zone.join("worktrees").join(agent.as_str()).exists())
    }

    async fn unsaved_work(
        &self,
        checkout: &Path,
        _default_branch: Option<&str>,
    ) -> AppResult<crate::ports::UnsavedWork> {
        lock(&self.unsaved)
            .get(checkout)
            .cloned()
            .unwrap_or_else(|| Ok(crate::ports::UnsavedWork::default()))
            .map_err(AppError::Runtime)
    }

    async fn sync_worktree(&self, worktree: &Path, target: &str) -> AppResult<SyncOutcome> {
        lock(&self.synced).push((worktree.to_path_buf(), target.to_owned()));
        Ok(SyncOutcome::UpToDate)
    }

    async fn remove_worktree(&self, _zone: &Path, worktree: &Path) -> AppResult<WorktreeRemoval> {
        let blocked = lock(&self.block_remove).take();
        if let Some(receiver) = blocked {
            let _ = receiver.await;
        }
        lock(&self.removed).push(worktree.to_path_buf());
        if *lock(&self.fail_remove) {
            *lock(&self.fail_remove) = false;
            return Err(AppError::Runtime("fake worktree remove failed".into()));
        }
        if *lock(&self.keep_dirty) {
            *lock(&self.keep_dirty) = false;
            return Ok(WorktreeRemoval::KeptWithChanges);
        }
        Ok(WorktreeRemoval::Removed)
    }

    async fn create_first_commit(&self, _repo: &Path) -> AppResult<()> {
        Ok(())
    }

    async fn branch_review(
        &self,
        _repo: &Path,
        _worktree: &Path,
        target: &str,
    ) -> AppResult<BranchReview> {
        if let Some(result) = lock(&self.branch_reviews).pop_front() {
            return result;
        }
        Ok(BranchReview {
            branch: "kas/fake/agent".into(),
            target: target.to_owned(),
            commits_ahead: 0,
            files: Vec::new(),
            uncommitted_files: 0,
            conflicts: Vec::new(),
        })
    }

    async fn merge_branch(
        &self,
        _repo: &Path,
        _worktree: &Path,
        _target: &str,
        _message: &str,
    ) -> AppResult<MergeOutcome> {
        if let Some(result) = lock(&self.merge_outcomes).pop_front() {
            return result;
        }
        Ok(MergeOutcome::NothingToMerge)
    }

    async fn record_hand_in(&self, _worktree: &Path, _message: &str) -> AppResult<HandInHead> {
        Ok(self.hand_ins.record())
    }

    async fn keep_commit(&self, repo: &Path, task: &str, commit: &str) -> AppResult<()> {
        self.hand_ins.keep(repo, task, commit);
        Ok(())
    }

    async fn release_commit(&self, repo: &Path, task: &str) -> AppResult<()> {
        self.hand_ins.release(repo, task);
        Ok(())
    }

    async fn commit_exists(&self, _repo: &Path, commit: &str) -> AppResult<bool> {
        Ok(self.hand_ins.exists(commit))
    }

    async fn is_ancestor(&self, _repo: &Path, commit: &str, rev: &str) -> AppResult<bool> {
        Ok(self.hand_ins.is_merged(commit) || self.hand_ins.is_stacked(commit, rev))
    }

    async fn unseen_head(
        &self,
        _repo: &Path,
        _branch: &str,
        commit: &str,
        _target: &str,
    ) -> AppResult<Option<String>> {
        Ok(self.hand_ins.head_past(commit))
    }

    async fn lookalikes(
        &self,
        _repo: &Path,
        commit: &str,
        _target: &str,
    ) -> AppResult<Vec<(String, String)>> {
        Ok(self.hand_ins.lookalikes(commit))
    }

    async fn held_work(
        &self,
        _repo: &Path,
        base: Option<&str>,
        commit: &str,
        _target: &str,
    ) -> AppResult<Option<HeldWork>> {
        Ok(self.hand_ins.held(base, commit))
    }

    async fn missing_commits(
        &self,
        _repo: &Path,
        _branch: &str,
        commit: &str,
        _target: &str,
    ) -> AppResult<Option<Vec<MissingCommit>>> {
        Ok(self.hand_ins.absent(commit))
    }

    async fn commit_review(
        &self,
        repo: &Path,
        _branch: &str,
        target: &str,
        _commit: &str,
    ) -> AppResult<BranchReview> {
        self.branch_review(repo, repo, target).await
    }

    async fn merge_commit(
        &self,
        repo: &Path,
        commit: &str,
        target: &str,
        message: &str,
    ) -> AppResult<MergeOutcome> {
        self.hand_ins.used(commit);
        let outcome = self.merge_branch(repo, repo, target, message).await?;
        if matches!(
            outcome,
            MergeOutcome::Merged { .. } | MergeOutcome::NothingToMerge
        ) {
            self.hand_ins.merged(commit);
        }
        Ok(outcome)
    }

    async fn candidate_commit(
        &self,
        repo: &Path,
        commit: &str,
        target: &str,
        message: &str,
    ) -> AppResult<CandidateOutcome> {
        self.hand_ins.used(commit);
        self.merge_candidate(repo, repo, target, message).await
    }

    async fn push_commit(
        &self,
        repo: &Path,
        commit: &str,
        branch: &str,
        remote: &str,
        auth: Option<&PushAuth>,
    ) -> AppResult<PushOutcome> {
        self.hand_ins.used(commit);
        self.pushes.record(repo, branch, remote, auth)
    }

    async fn target_dirty(&self, _repo: &Path, _target: &str) -> AppResult<Vec<String>> {
        if let Some(result) = lock(&self.target_dirty).pop_front() {
            return result;
        }
        Ok(Vec::new())
    }

    async fn create_checkpoint(
        &self,
        worktree: &Path,
        task: &str,
        label: &str,
        number: Option<u32>,
    ) -> AppResult<Checkpoint> {
        lock(&self.create_calls).push((
            worktree.to_path_buf(),
            task.to_owned(),
            label.to_owned(),
            number,
        ));
        if let Some(result) = lock(&self.checkpoints).pop_front() {
            return result;
        }
        Ok(Checkpoint {
            number: number.unwrap_or(1),
            label: label.to_owned(),
            created_at: 0,
            commit: "fake-commit".into(),
            head: "fake-head".into(),
            files: 0,
            added: 0,
            removed: 0,
        })
    }

    async fn list_checkpoints(&self, worktree: &Path, _task: &str) -> AppResult<CheckpointList> {
        if let Some(result) = lock(&self.checkpoint_lists).pop_front() {
            if let Ok(list) = &result {
                lock(&self.last_checkpoint_lists).insert(worktree.to_path_buf(), list.clone());
            }
            return result;
        }
        if let Some(list) = lock(&self.last_checkpoint_lists).get(worktree).cloned() {
            return Ok(list);
        }
        Ok(CheckpointList {
            items: Vec::new(),
            current: None,
        })
    }

    async fn checkpoint_diff(
        &self,
        _worktree: &Path,
        _task: &str,
        _number: u32,
    ) -> AppResult<Vec<FileChange>> {
        if let Some(result) = lock(&self.checkpoint_diffs).pop_front() {
            return result;
        }
        Ok(Vec::new())
    }

    async fn restore_checkpoint(&self, worktree: &Path, task: &str, number: u32) -> AppResult<()> {
        lock(&self.restore_calls).push((worktree.to_path_buf(), task.to_owned(), number));
        if let Some(result) = lock(&self.restores).pop_front() {
            return result;
        }
        Ok(())
    }

    async fn checkpoint_tasks(&self, _repo: &Path) -> AppResult<Vec<(String, i64)>> {
        if let Some(result) = lock(&self.checkpoint_task_lists).pop_front() {
            return result;
        }
        Ok(Vec::new())
    }

    async fn delete_checkpoints(
        &self,
        _repo: &Path,
        _task: &str,
        _keep_newest: u32,
    ) -> AppResult<u32> {
        if let Some(result) = lock(&self.deletes).pop_front() {
            return result;
        }
        Ok(0)
    }

    async fn head_commit(&self, worktree: &Path) -> AppResult<Option<String>> {
        Ok(lock(&self.heads).get(worktree).cloned())
    }

    async fn changed_paths(&self, worktree: &Path, base: &str) -> AppResult<Vec<String>> {
        self.changed_calls
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if lock(&self.fail_changed).remove(worktree) {
            return Err(AppError::Runtime("fake changed_paths failed".into()));
        }
        let key = (worktree.to_path_buf(), base.to_owned());
        if let Some(paths) = lock(&self.changed_against).get(&key) {
            return Ok(paths.clone());
        }
        Ok(lock(&self.changed)
            .get(worktree)
            .cloned()
            .unwrap_or_default())
    }

    async fn merge_candidate(
        &self,
        repo: &Path,
        worktree: &Path,
        target: &str,
        message: &str,
    ) -> AppResult<CandidateOutcome> {
        lock(&self.candidate_calls).push((
            repo.to_path_buf(),
            worktree.to_path_buf(),
            target.to_owned(),
            message.to_owned(),
        ));
        self.wait_candidate().await;
        if let Some(result) = lock(&self.candidate_outcomes).pop_front() {
            return result;
        }
        Ok(CandidateOutcome::NothingToMerge)
    }

    async fn checkout_scratch(
        &self,
        zone: &Path,
        repo: &Path,
        repo_name: &str,
        commit: &str,
    ) -> AppResult<PathBuf> {
        lock(&self.scratch_calls).push((
            zone.to_path_buf(),
            repo.to_path_buf(),
            repo_name.to_owned(),
            commit.to_owned(),
        ));
        if let Some(result) = lock(&self.scratch_outcomes).pop_front() {
            return result;
        }
        Ok(zone.join("merge").join(repo_name))
    }

    async fn advance_target(
        &self,
        repo: &Path,
        target: &str,
        expected: &str,
        commit: &str,
    ) -> AppResult<AdvanceOutcome> {
        lock(&self.advance_calls).push((
            repo.to_path_buf(),
            target.to_owned(),
            expected.to_owned(),
            commit.to_owned(),
        ));
        self.wait_advance().await;
        if let Some(result) = lock(&self.advance_outcomes).pop_front() {
            return result;
        }
        Ok(AdvanceOutcome::Advanced)
    }

    async fn repo_status(&self, _repo: &Path) -> AppResult<RepoGitStatus> {
        Ok(RepoGitStatus {
            dirty_files: 0,
            ahead: 0,
            behind: 0,
        })
    }

    async fn push_branch(
        &self,
        _repo: &Path,
        worktree: &Path,
        branch: &str,
        remote: &str,
        auth: Option<&PushAuth>,
    ) -> AppResult<PushOutcome> {
        self.pushes.record(worktree, branch, remote, auth)
    }
}
