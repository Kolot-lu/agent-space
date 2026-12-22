//! Read side for the wire and MCP: stored links and a fresh token check.

use super::service::ForgeService;
use crate::ports::ForgeAccount;
use crate::{AppError, AppResult};
use kas_domain::{ForgeLink, ProjectId, TaskId};

impl ForgeService {
    /// Every forge link of `project`, oldest first.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the project is missing, or storage failures.
    pub async fn links(&self, project: ProjectId) -> AppResult<Vec<ForgeLink>> {
        crate::services::lookup::load_project(&self.deps, project).await?;
        self.links.list_project(project).await
    }

    /// Forge links of one task.
    ///
    /// # Errors
    /// Storage failures.
    pub async fn task_links(&self, task: TaskId) -> AppResult<Vec<ForgeLink>> {
        self.links.list_task(task).await
    }

    /// Asks the forge who the stored token belongs to and which scopes it has.
    ///
    /// # Errors
    /// [`AppError::Validation`] when the project is not connected or the forge refuses the
    /// token, [`AppError::Busy`] on rate limits, or storage failures.
    pub async fn verify(&self, project: ProjectId) -> AppResult<ForgeAccount> {
        let Some(ctx) = self.load_ctx(project).await? else {
            return Err(AppError::Validation("forge is not connected".into()));
        };
        ctx.client
            .verify(&ctx.auth)
            .await
            .map_err(|err| ctx.scrub_error(&err))
    }
}
