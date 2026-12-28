//! Adding and removing a task's decisions, and telling the agent that works on it.

use super::ReviewService;
use crate::services::lookup::save_task;
use crate::{AppResult, ProjectScope};
use kas_domain::{Sender, Task, TaskId};

impl ReviewService {
    /// Records a decision about a task.
    ///
    /// The assignee gets one note with it, unless it added it itself. In review the work is
    /// marked as made for the old text and an open reviewer run is cancelled.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`], [`crate::AppError::Domain`] for a finished task or a
    /// text out of bounds, or storage failures.
    pub async fn add_decision(
        &self,
        scope: ProjectScope,
        id: TaskId,
        text: &str,
        by: Sender,
    ) -> AppResult<Task> {
        let mut task = self.load_task(scope, id).await?;
        task.add_decision(text, by.clone(), self.deps.clock.now())?;
        let added = task
            .decisions()
            .last()
            .map_or_else(String::new, |decision| decision.text.clone());
        let task = self.store_decisions(task).await?;
        let body = format!(
            "Your task \"{}\" ({}) has a new decision:\n{added}",
            task.title().as_str(),
            task.id()
        );
        self.note_assignee(&task, by, "task decision added", body)
            .await?;
        Ok(task)
    }

    /// Takes back decision `number`, counted from 1.
    ///
    /// # Errors
    /// As [`ReviewService::add_decision`], and for a number the task does not have.
    pub async fn remove_decision(
        &self,
        scope: ProjectScope,
        id: TaskId,
        number: u32,
        by: Sender,
    ) -> AppResult<Task> {
        let mut task = self.load_task(scope, id).await?;
        let removed = task.remove_decision(number, by.clone(), self.deps.clock.now())?;
        let task = self.store_decisions(task).await?;
        let body = format!(
            "A decision of your task \"{}\" ({}) no longer counts:\n{}",
            task.title().as_str(),
            task.id(),
            removed.text
        );
        self.note_assignee(&task, by, "task decision removed", body)
            .await?;
        Ok(task)
    }

    async fn store_decisions(&self, task: Task) -> AppResult<Task> {
        let task = save_task(&self.deps, task).await?;
        if task.awaits_approval() {
            self.cancel_open_review(task.id()).await;
        }
        Ok(task)
    }
}
