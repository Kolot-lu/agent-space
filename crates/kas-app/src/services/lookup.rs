//! Shared [`AppError::NotFound`] helpers for service loaders.

use crate::{AppError, AppEvent, AppResult, Deps};
use kas_domain::Task;

/// Converts a missing optional into [`AppError::NotFound`].
pub(crate) fn not_found<T>(entity: &'static str, id: String, value: Option<T>) -> AppResult<T> {
    value.ok_or(AppError::NotFound { entity, id })
}

/// Persists `task` and publishes [`AppEvent::TaskSaved`].
pub(crate) async fn save_task(deps: &Deps, task: Task) -> AppResult<Task> {
    deps.tasks.save(&task).await?;
    deps.bus.publish(AppEvent::TaskSaved { task: task.clone() });
    Ok(task)
}
