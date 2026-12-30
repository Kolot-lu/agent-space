//! Workspace that returns deterministic worktree paths under a root directory.

mod hand_in;
mod port;
mod push;
mod snapshot;

use crate::AppResult;
use crate::ports::{
    AdvanceOutcome, BranchReview, CandidateOutcome, Checkpoint, CheckpointList, FileChange,
    MergeOutcome,
};
use crate::testing::util::lock;
pub use push::PushCall;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::{Notify, oneshot};

/// Workspace that returns deterministic worktree paths under a root directory.
pub struct FakeWorkspace {
    #[allow(dead_code)]
    root: PathBuf,
    pub(super) created: Mutex<Vec<(PathBuf, String, PathBuf)>>,
    pub(super) removed: Mutex<Vec<PathBuf>>,
    pub(super) keep_dirty: Mutex<bool>,
    pub(super) fail_remove: Mutex<bool>,
    pub(super) block_remove: Mutex<Option<oneshot::Receiver<()>>>,
    pub(super) branch_reviews: Mutex<VecDeque<AppResult<BranchReview>>>,
    pub(super) merge_outcomes: Mutex<VecDeque<AppResult<MergeOutcome>>>,
    pub(super) target_dirty: Mutex<VecDeque<AppResult<Vec<String>>>>,
    pub(super) checkpoints: Mutex<VecDeque<AppResult<Checkpoint>>>,
    pub(super) checkpoint_lists: Mutex<VecDeque<AppResult<CheckpointList>>>,
    pub(super) last_checkpoint_lists: Mutex<HashMap<PathBuf, CheckpointList>>,
    pub(super) checkpoint_diffs: Mutex<VecDeque<AppResult<Vec<FileChange>>>>,
    pub(super) restores: Mutex<VecDeque<AppResult<()>>>,
    #[allow(clippy::type_complexity)]
    pub(super) checkpoint_task_lists: Mutex<VecDeque<AppResult<Vec<(String, i64)>>>>,
    pub(super) deletes: Mutex<VecDeque<AppResult<u32>>>,
    #[allow(clippy::type_complexity)]
    pub(super) create_calls: Mutex<Vec<(PathBuf, String, String, Option<u32>)>>,
    pub(super) restore_calls: Mutex<Vec<(PathBuf, String, u32)>>,
    pub(super) changed: Mutex<HashMap<PathBuf, Vec<String>>>,
    pub(super) changed_against: Mutex<HashMap<(PathBuf, String), Vec<String>>>,
    pub(super) heads: Mutex<HashMap<PathBuf, String>>,
    pub(super) fail_changed: Mutex<HashSet<PathBuf>>,
    pub(super) changed_calls: AtomicUsize,
    pub(super) synced: Mutex<Vec<(PathBuf, String)>>,
    pub(super) candidate_outcomes: Mutex<VecDeque<AppResult<CandidateOutcome>>>,
    pub(super) scratch_outcomes: Mutex<VecDeque<AppResult<PathBuf>>>,
    pub(super) advance_outcomes: Mutex<VecDeque<AppResult<AdvanceOutcome>>>,
    #[allow(clippy::type_complexity)]
    pub(super) candidate_calls: Mutex<Vec<(PathBuf, PathBuf, String, String)>>,
    #[allow(clippy::type_complexity)]
    pub(super) scratch_calls: Mutex<Vec<(PathBuf, PathBuf, String, String)>>,
    #[allow(clippy::type_complexity)]
    pub(super) advance_calls: Mutex<Vec<(PathBuf, String, String, String)>>,
    pub(super) candidate_gate: Mutex<Option<Arc<Notify>>>,
    pub(super) advance_gate: Mutex<Option<Arc<Notify>>>,
    pushes: push::PushScript,
    hand_ins: hand_in::HandInScript,
    snapshots: snapshot::SnapshotScript,
    pub(super) unsaved: Mutex<HashMap<PathBuf, Result<crate::ports::UnsavedWork, String>>>,
}

impl FakeWorkspace {
    /// Creates a workspace that places worktrees under `root`.
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            created: Mutex::new(Vec::new()),
            removed: Mutex::new(Vec::new()),
            keep_dirty: Mutex::new(false),
            fail_remove: Mutex::new(false),
            block_remove: Mutex::new(None),
            branch_reviews: Mutex::new(VecDeque::new()),
            merge_outcomes: Mutex::new(VecDeque::new()),
            target_dirty: Mutex::new(VecDeque::new()),
            checkpoints: Mutex::new(VecDeque::new()),
            checkpoint_lists: Mutex::new(VecDeque::new()),
            last_checkpoint_lists: Mutex::new(HashMap::new()),
            checkpoint_diffs: Mutex::new(VecDeque::new()),
            restores: Mutex::new(VecDeque::new()),
            checkpoint_task_lists: Mutex::new(VecDeque::new()),
            deletes: Mutex::new(VecDeque::new()),
            create_calls: Mutex::new(Vec::new()),
            restore_calls: Mutex::new(Vec::new()),
            changed: Mutex::new(HashMap::new()),
            changed_against: Mutex::new(HashMap::new()),
            heads: Mutex::new(HashMap::new()),
            fail_changed: Mutex::new(HashSet::new()),
            changed_calls: AtomicUsize::new(0),
            synced: Mutex::new(Vec::new()),
            candidate_outcomes: Mutex::new(VecDeque::new()),
            scratch_outcomes: Mutex::new(VecDeque::new()),
            advance_outcomes: Mutex::new(VecDeque::new()),
            candidate_calls: Mutex::new(Vec::new()),
            scratch_calls: Mutex::new(Vec::new()),
            advance_calls: Mutex::new(Vec::new()),
            candidate_gate: Mutex::new(None),
            advance_gate: Mutex::new(None),
            pushes: push::PushScript::default(),
            hand_ins: hand_in::HandInScript::default(),
            snapshots: snapshot::SnapshotScript::default(),
            unsaved: Mutex::default(),
        }
    }

    /// Worktrees created so far: `(zone, agent name, path)`.
    #[must_use]
    pub fn created(&self) -> Vec<(PathBuf, String, PathBuf)> {
        lock(&self.created).clone()
    }

    /// Paths passed to [`crate::ports::Workspace::remove_worktree`].
    #[must_use]
    pub fn removed(&self) -> Vec<PathBuf> {
        lock(&self.removed).clone()
    }

    /// Next [`crate::ports::Workspace::remove_worktree`] returns [`crate::ports::WorktreeRemoval::KeptWithChanges`].
    pub fn keep_next_remove_dirty(&self) {
        *lock(&self.keep_dirty) = true;
    }

    /// Next [`crate::ports::Workspace::remove_worktree`] returns a runtime error.
    pub fn fail_next_remove(&self) {
        *lock(&self.fail_remove) = true;
    }

    /// Next [`crate::ports::Workspace::remove_worktree`] waits until the returned sender is dropped or sent.
    pub fn block_next_remove(&self) -> oneshot::Sender<()> {
        let (sender, receiver) = oneshot::channel();
        *lock(&self.block_remove) = Some(receiver);
        sender
    }

    /// Queues the next [`crate::ports::Workspace::branch_review`] result.
    pub fn push_branch_review(&self, result: AppResult<BranchReview>) {
        lock(&self.branch_reviews).push_back(result);
    }

    /// Queues the next [`crate::ports::Workspace::merge_branch`] result.
    pub fn push_merge_outcome(&self, result: AppResult<MergeOutcome>) {
        lock(&self.merge_outcomes).push_back(result);
    }

    /// Queues the next [`crate::ports::Workspace::target_dirty`] result.
    pub fn push_target_dirty(&self, result: AppResult<Vec<String>>) {
        lock(&self.target_dirty).push_back(result);
    }

    /// Queues the next [`crate::ports::Workspace::create_checkpoint`] result.
    pub fn push_checkpoint(&self, result: AppResult<Checkpoint>) {
        lock(&self.checkpoints).push_back(result);
    }

    /// Queues the next [`crate::ports::Workspace::list_checkpoints`] result.
    pub fn push_checkpoint_list(&self, result: AppResult<CheckpointList>) {
        lock(&self.checkpoint_lists).push_back(result);
    }

    /// Queues the next [`crate::ports::Workspace::checkpoint_diff`] result.
    pub fn push_checkpoint_diff(&self, result: AppResult<Vec<FileChange>>) {
        lock(&self.checkpoint_diffs).push_back(result);
    }

    /// Queues the next [`crate::ports::Workspace::restore_checkpoint`] result.
    pub fn push_restore(&self, result: AppResult<()>) {
        lock(&self.restores).push_back(result);
    }

    /// Queues the next [`crate::ports::Workspace::checkpoint_tasks`] result.
    pub fn push_checkpoint_tasks(&self, result: AppResult<Vec<(String, i64)>>) {
        lock(&self.checkpoint_task_lists).push_back(result);
    }

    /// Queues the next [`crate::ports::Workspace::delete_checkpoints`] result.
    pub fn push_delete_checkpoints(&self, result: AppResult<u32>) {
        lock(&self.deletes).push_back(result);
    }

    /// Calls made to [`crate::ports::Workspace::create_checkpoint`]:
    /// `(worktree, task, label, number)`.
    #[must_use]
    pub fn create_checkpoint_calls(&self) -> Vec<(PathBuf, String, String, Option<u32>)> {
        lock(&self.create_calls).clone()
    }

    /// Calls made to [`crate::ports::Workspace::restore_checkpoint`]: `(worktree, task, number)`.
    #[must_use]
    pub fn restore_checkpoint_calls(&self) -> Vec<(PathBuf, String, u32)> {
        lock(&self.restore_calls).clone()
    }

    /// Sets the live changed paths returned for `worktree`.
    pub fn set_changed_paths(&self, worktree: PathBuf, paths: Vec<String>) {
        lock(&self.changed).insert(worktree, paths);
    }

    /// Sets the changed paths of `worktree` when asked against `base`, which wins over
    /// [`Self::set_changed_paths`].
    pub fn set_changed_paths_against(&self, worktree: PathBuf, base: &str, paths: Vec<String>) {
        lock(&self.changed_against).insert((worktree, base.to_owned()), paths);
    }

    /// Sets the commit [`crate::ports::Workspace::head_commit`] reports for `worktree`.
    pub fn set_head_commit(&self, worktree: PathBuf, commit: &str) {
        lock(&self.heads).insert(worktree, commit.to_owned());
    }

    /// Next [`crate::ports::Workspace::changed_paths`] for `worktree` returns a runtime error.
    pub fn fail_changed_paths(&self, worktree: PathBuf) {
        lock(&self.fail_changed).insert(worktree);
    }

    /// How many times [`crate::ports::Workspace::changed_paths`] ran.
    #[must_use]
    pub fn changed_path_calls(&self) -> usize {
        self.changed_calls.load(Ordering::SeqCst)
    }

    /// Calls made to [`crate::ports::Workspace::sync_worktree`]: `(worktree, target)`.
    #[must_use]
    pub fn synced(&self) -> Vec<(PathBuf, String)> {
        lock(&self.synced).clone()
    }

    /// Queues the next [`crate::ports::Workspace::merge_candidate`] result.
    pub fn push_candidate_outcome(&self, result: AppResult<CandidateOutcome>) {
        lock(&self.candidate_outcomes).push_back(result);
    }

    /// Queues the next [`crate::ports::Workspace::checkout_scratch`] result.
    pub fn push_scratch_path(&self, result: AppResult<PathBuf>) {
        lock(&self.scratch_outcomes).push_back(result);
    }

    /// Queues the next [`crate::ports::Workspace::advance_target`] result.
    pub fn push_advance_outcome(&self, result: AppResult<AdvanceOutcome>) {
        lock(&self.advance_outcomes).push_back(result);
    }

    /// Calls made to [`crate::ports::Workspace::merge_candidate`]:
    /// `(repo, worktree, target, message)`.
    #[must_use]
    pub fn merge_candidate_calls(&self) -> Vec<(PathBuf, PathBuf, String, String)> {
        lock(&self.candidate_calls).clone()
    }

    /// Calls made to [`crate::ports::Workspace::checkout_scratch`]:
    /// `(zone, repo, repo_name, commit)`.
    #[must_use]
    pub fn checkout_scratch_calls(&self) -> Vec<(PathBuf, PathBuf, String, String)> {
        lock(&self.scratch_calls).clone()
    }

    /// Calls made to [`crate::ports::Workspace::advance_target`]:
    /// `(repo, target, expected, commit)`.
    #[must_use]
    pub fn advance_target_calls(&self) -> Vec<(PathBuf, String, String, String)> {
        lock(&self.advance_calls).clone()
    }

    /// Next [`crate::ports::Workspace::merge_candidate`] waits on the returned [`Notify`].
    pub fn hold_merge_candidate(&self) -> Arc<Notify> {
        hold_gate(&self.candidate_gate)
    }

    /// Releases a [`Self::hold_merge_candidate`] wait.
    pub fn release_merge_candidate(&self) {
        release_gate(&self.candidate_gate);
    }

    /// Next [`crate::ports::Workspace::advance_target`] waits on the returned [`Notify`].
    pub fn hold_advance_target(&self) -> Arc<Notify> {
        hold_gate(&self.advance_gate)
    }

    /// Releases a [`Self::hold_advance_target`] wait.
    pub fn release_advance_target(&self) {
        release_gate(&self.advance_gate);
    }

    pub(super) async fn wait_candidate(&self) {
        wait_gate(&self.candidate_gate).await;
    }

    pub(super) async fn wait_advance(&self) {
        wait_gate(&self.advance_gate).await;
    }
}

fn hold_gate(slot: &Mutex<Option<Arc<Notify>>>) -> Arc<Notify> {
    let notify = Arc::new(Notify::new());
    *lock(slot) = Some(Arc::clone(&notify));
    notify
}

fn release_gate(slot: &Mutex<Option<Arc<Notify>>>) {
    if let Some(notify) = lock(slot).take() {
        notify.notify_one();
    }
}

async fn wait_gate(slot: &Mutex<Option<Arc<Notify>>>) {
    let notify = lock(slot).clone();
    if let Some(notify) = notify {
        notify.notified().await;
    }
}

impl FakeWorkspace {
    /// What [`crate::ports::Workspace::unsaved_work`] answers for `checkout`; `Err` fails it.
    pub fn set_unsaved(&self, checkout: PathBuf, work: Result<crate::ports::UnsavedWork, String>) {
        crate::testing::util::lock(&self.unsaved).insert(checkout, work);
    }
}
