//! Shared [`AppError::NotFound`] helpers for service loaders.

use crate::{AppError, AppEvent, AppResult, Deps};
use kas_domain::{Project, ProjectId, Task};

/// Converts a missing optional into [`AppError::NotFound`].
pub(crate) fn not_found<T>(entity: &'static str, id: String, value: Option<T>) -> AppResult<T> {
    value.ok_or(AppError::NotFound { entity, id })
}

/// Loads a project by id, mapping a missing row to [`AppError::NotFound`].
pub(crate) async fn load_project(deps: &Deps, id: ProjectId) -> AppResult<Project> {
    not_found("project", id.to_string(), deps.projects.get(id).await?)
}

/// Persists `task` and publishes [`AppEvent::TaskSaved`].
pub(crate) async fn save_task(deps: &Deps, task: Task) -> AppResult<Task> {
    deps.tasks.save(&task).await?;
    deps.bus.publish(AppEvent::TaskSaved { task: task.clone() });
    Ok(task)
}
