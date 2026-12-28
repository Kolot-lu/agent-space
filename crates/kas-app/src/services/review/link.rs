//! Linking tasks to each other.

use super::ReviewService;
use crate::services::lookup::save_task;
use crate::{AppResult, ProjectScope};
use kas_domain::{Task, TaskId, TaskLinkKind, change_link};

impl ReviewService {
    /// Links `task` to `other`, or removes that link, and returns `task` as it is then.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`], [`crate::AppError::Domain`] for a link that is not
    /// allowed (see [`change_link`]), or storage failures.
    pub async fn link_tasks(
        &self,
        scope: ProjectScope,
        task: TaskId,
        other: TaskId,
        kind: TaskLinkKind,
        remove: bool,
    ) -> AppResult<Task> {
        // Two links made at once must not close a circle between them.
        let _decision = self.decisions.lock().await;
        let source = self.load_task(scope, task).await?;
        self.load_task(scope, other).await?;
        let tasks = self.deps.tasks.list_by_project(source.project_id()).await?;
        match change_link(&tasks, task, other, kind, remove)? {
            None => Ok(source),
            Some(changed) if changed.id() == task => save_task(&self.deps, changed).await,
            Some(changed) => {
                save_task(&self.deps, changed).await?;
                Ok(source)
            }
        }
    }
}
