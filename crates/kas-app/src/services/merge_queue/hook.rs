//! [`ReviewService`] hooks for the merge queue.

use crate::services::review::ReviewService;

use super::service::MergeQueueService;
use crate::services::review::{ApproveOutcome, RepoMerge, RepoReview};
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{Task, TaskId};
use std::sync::Arc;

impl ReviewService {
    /// Binds the merge queue used when a checkout's repo has merge checks.
    pub fn bind_merge_queue(&self, queue: Arc<MergeQueueService>) {
        *crate::services::lock(&self.merge_queue) = Some(queue);
    }

    /// True while the merge queue still has work to do for `task`.
    pub(crate) async fn queued(&self, task: &Task) -> AppResult<bool> {
        let Some(queue) = crate::services::lock(&self.merge_queue).clone() else {
            return Ok(false);
        };
        queue.task_queued(task).await
    }

    pub(crate) async fn try_enqueue(
        &self,
        task: &Task,
        repos: &[RepoReview],
    ) -> AppResult<Option<ApproveOutcome>> {
        let Some(queue) = crate::services::lock(&self.merge_queue).clone() else {
            return Ok(None);
        };
        if queue.task_queued(task).await? {
            return Err(AppError::Validation("already queued for merge".into()));
        }
        if !queue.applies(task, repos).await? {
            return Ok(None);
        }
        Ok(Some(ApproveOutcome::Queued {
            repos: queue.enqueue(task, repos).await?,
        }))
    }

    /// Cancels active queue entries when send-back runs and the queue is bound.
    pub(crate) async fn cancel_queued_task(&self, task: TaskId) -> AppResult<()> {
        let Some(queue) = crate::services::lock(&self.merge_queue).clone() else {
            return Ok(());
        };
        queue.cancel_task(task).await.map(|_| ())
    }

    /// Marks a task done after every merge-queue entry merged.
    pub(crate) async fn complete_queued(
        &self,
        scope: ProjectScope,
        task_id: TaskId,
        merges: &[RepoMerge],
    ) -> AppResult<()> {
        let task = self.load_task(scope, task_id).await?;
        self.finish_done(scope, &task, merges, None).await
    }

    /// Marks the task done and runs the shared post-approve side effects.
    pub(crate) async fn finish_done(
        &self,
        scope: ProjectScope,
        task: &Task,
        merges: &[RepoMerge],
        branch_target: Option<&str>,
    ) -> AppResult<()> {
        let done = self
            .transition(scope, task.id(), kas_domain::TaskCommand::Approve)
            .await?;
        let note = crate::services::review::approve::done_note(
            done.title().as_str(),
            merges,
            branch_target,
        );
        self.notify_coordinator(task.project_id(), note).await;
        crate::services::hand_in::release(&self.deps, &done).await;
        if let Some(checkpoints) = &self.checkpoints
            && let Err(err) = checkpoints.prune().await
        {
            tracing::warn!(%err, "checkpoint prune after approve failed");
        }
        if let Some(autonomy) = &self.autonomy
            && let Err(err) = autonomy.on_task_done(done.id()).await
        {
            tracing::warn!(%err, "autonomy on_task_done failed");
        }
        Ok(())
    }
}
