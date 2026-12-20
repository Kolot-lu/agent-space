//! Agent and assigned-task lookup used by [`ReportService`].

use super::service::ReportService;
use crate::{AppError, AppResult};
use kas_domain::{Agent, AgentId, ProjectId, Task, TaskStatus};

impl ReportService {
    pub(super) async fn load_agent(&self, agent: AgentId) -> AppResult<Agent> {
        crate::services::lookup::not_found(
            "agent",
            agent.to_string(),
            self.deps.agents.get(agent).await?,
        )
    }

    pub(super) async fn assigned_task(&self, agent: AgentId) -> AppResult<Task> {
        let project = self.load_agent(agent).await?.project_id();
        self.deps
            .tasks
            .list_by_project(project)
            .await?
            .into_iter()
            .find(|task| task.assignee() == Some(agent))
            .ok_or_else(|| AppError::NotFound {
                entity: "task",
                id: agent.to_string(),
            })
    }

    pub(super) async fn in_progress_task(
        &self,
        agent: AgentId,
        project: ProjectId,
    ) -> AppResult<Option<Task>> {
        Ok(self
            .deps
            .tasks
            .list_by_project(project)
            .await?
            .into_iter()
            .find(|task| {
                task.assignee() == Some(agent) && matches!(task.status(), TaskStatus::InProgress)
            }))
    }
}
