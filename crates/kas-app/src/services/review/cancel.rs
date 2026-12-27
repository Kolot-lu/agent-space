//! Giving a task up, so that nothing of it is merged, and taking that back.

use super::ReviewService;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{Sender, Task, TaskId, TaskStatus};

/// Outcome of [`ReviewService::cancel_task`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancelledTask {
    /// The task as it is now.
    pub task: Task,
    /// Open tasks that depend on it; it no longer holds them back.
    pub dependents: Vec<Task>,
}

impl ReviewService {
    /// Cancels a task that is not done. A queued merge and an open reviewer run are
    /// cancelled and the hand-in is forgotten. Worktrees and branches stay as they are, and
    /// the assignee is told to stop; its turn is not interrupted.
    ///
    /// # Errors
    /// [`AppError::NotFound`], [`AppError::Validation`] for a done or cancelled task,
    /// [`AppError::Domain`] for a too long reason, or storage failures.
    pub async fn cancel_task(
        &self,
        scope: ProjectScope,
        id: TaskId,
        reason: Option<String>,
        by: Sender,
    ) -> AppResult<CancelledTask> {
        let _decision = self.decisions.lock().await;
        let mut task = self.load_task(scope, id).await?;
        if matches!(task.status(), TaskStatus::Done | TaskStatus::Cancelled) {
            return Err(AppError::Validation(format!(
                "a {} task cannot be cancelled",
                task.status().name()
            )));
        }
        let before = task.clone();
        task.cancel(reason, by.clone(), self.deps.clock.now())?;
        self.cancel_queued_task(id).await?;
        let task = crate::services::lookup::save_task(&self.deps, task).await?;
        self.cancel_open_review(id).await;
        crate::services::hand_in::release(&self.deps, &before).await;
        self.note_assignee(&task, by.clone(), "task cancelled", cancelled_note(&task))
            .await?;
        if by == Sender::User {
            let note = format!("{} was cancelled by the user.", task.title().as_str());
            self.notify_coordinator(task.project_id(), note).await;
        }
        let dependents = self
            .deps
            .tasks
            .list_by_project(task.project_id())
            .await?
            .into_iter()
            .filter(|other| other.depends_on().contains(&id))
            .filter(|other| !matches!(other.status(), TaskStatus::Done | TaskStatus::Cancelled))
            .collect();
        Ok(CancelledTask { task, dependents })
    }

    /// Brings a cancelled task back as not started, without an assignee.
    ///
    /// # Errors
    /// [`AppError::NotFound`], [`AppError::Domain`] unless the task is cancelled, or storage
    /// failures.
    pub async fn reopen_task(&self, scope: ProjectScope, id: TaskId) -> AppResult<Task> {
        let _decision = self.decisions.lock().await;
        let mut task = self.load_task(scope, id).await?;
        task.reopen(self.deps.clock.now())?;
        crate::services::lookup::save_task(&self.deps, task).await
    }
}

fn cancelled_note(task: &Task) -> String {
    let mut body = format!(
        "Your task \"{}\" ({}) was cancelled. Stop working on it; it will not be merged.",
        task.title().as_str(),
        task.id()
    );
    if let Some(reason) = task
        .cancellation()
        .and_then(|cancellation| cancellation.reason.as_deref())
    {
        body.push_str("\nReason: ");
        body.push_str(reason);
    }
    body
}
