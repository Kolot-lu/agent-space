//! Changing a task's title and description, and telling the agent that works on it.

use super::ReviewService;
use super::edit_note::changed_note;
use crate::{AppResult, ProjectScope};
use kas_domain::{MessageKind, Recipient, Sender, Task, TaskId, TaskTitle};
use std::sync::Weak;

/// Outcome of [`ReviewService::edit_task`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditedTask {
    /// The task as it is now.
    pub task: Task,
    /// False when the call asked for the text the task already has.
    pub changed: bool,
}

impl ReviewService {
    /// Replaces the title, the description or both; `None` leaves a field as it is.
    ///
    /// The assignee gets one note about what changed, unless it made the change itself. In
    /// review the handed-in work stays, marked as made for the old text, and an open
    /// reviewer run is cancelled.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`], [`crate::AppError::Domain`] for a done task, or
    /// storage failures.
    pub async fn edit_task(
        &self,
        scope: ProjectScope,
        id: TaskId,
        title: Option<TaskTitle>,
        description: Option<String>,
        by: Sender,
    ) -> AppResult<EditedTask> {
        let mut task = self.load_task(scope, id).await?;
        let before = task.clone();
        if !task.edit(title, description, by.clone(), self.deps.clock.now())? {
            return Ok(EditedTask {
                task,
                changed: false,
            });
        }
        let task = crate::services::lookup::save_task(&self.deps, task).await?;
        if task.awaits_approval() {
            self.cancel_open_review(id).await;
        }
        self.tell_assignee(&before, &task, by).await?;
        Ok(EditedTask {
            task,
            changed: true,
        })
    }

    pub(super) async fn cancel_open_review(&self, task: TaskId) {
        let reviewer = crate::services::lock(&self.reviewer)
            .as_ref()
            .and_then(Weak::upgrade);
        if let Some(reviewer) = reviewer
            && let Err(err) = reviewer.cancel_open_for_task(task).await
        {
            tracing::warn!(%err, "the open review of a changed task was not cancelled");
        }
    }

    async fn tell_assignee(&self, before: &Task, task: &Task, by: Sender) -> AppResult<()> {
        self.note_assignee(task, by, "task text changed", changed_note(before, task))
            .await
    }

    /// Mails the assignee of `task`, unless there is none, it was removed or it is `by`
    /// itself. A mail that fails is logged: the change is stored by now.
    pub(super) async fn note_assignee(
        &self,
        task: &Task,
        by: Sender,
        subject: &str,
        body: String,
    ) -> AppResult<()> {
        let Some(assignee) = task.assignee() else {
            return Ok(());
        };
        if by == (Sender::Agent { id: assignee }) {
            return Ok(());
        }
        let owner = self.deps.agents.get(assignee).await?;
        if owner.is_none_or(|agent| agent.is_removed()) {
            return Ok(());
        }
        let project = task.project_id();
        if let Err(err) = self
            .mailbox
            .send(
                ProjectScope::Project(project),
                project,
                by,
                Recipient::Agent { id: assignee },
                MessageKind::Note,
                subject.into(),
                body,
                None,
            )
            .await
        {
            tracing::warn!(%err, "the assignee was not told that the task changed");
        }
        Ok(())
    }
}
