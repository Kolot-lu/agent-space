//! Agent and assigned-task lookup used by [`ReportService`].

use super::service::ReportService;
use crate::{AppError, AppResult};
use kas_domain::{
    Agent, AgentId, ProjectId, Task, TaskId, TaskStatus, ambiguous_tasks, current_task,
};

impl ReportService {
    pub(super) async fn load_agent(&self, agent: AgentId) -> AppResult<Agent> {
        crate::services::lookup::not_found(
            "agent",
            agent.to_string(),
            self.deps.agents.get(agent).await?,
        )
    }

    /// The open task a completion report is about: the named one, else the agent's current one.
    /// A blocked task cannot be completed, so it is not picked without being named.
    pub(super) async fn report_task(
        &self,
        agent: &Agent,
        named: Option<TaskId>,
    ) -> AppResult<Option<Task>> {
        let tasks = self.deps.tasks.list_by_project(agent.project_id()).await?;
        if let Some(id) = named {
            return tasks
                .into_iter()
                .find(|task| task.id() == id && task.assignee() == Some(agent.id()))
                .map(Some)
                .ok_or_else(|| AppError::NotFound {
                    entity: "assigned task",
                    id: id.to_string(),
                });
        }
        refuse_ambiguous(&tasks, agent.id())?;
        Ok(current_task(&tasks, agent.id())
            .filter(|task| !matches!(task.status(), TaskStatus::Blocked { .. }))
            .cloned())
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

fn refuse_ambiguous(tasks: &[Task], agent: AgentId) -> AppResult<()> {
    let open: Vec<String> = ambiguous_tasks(tasks, agent)
        .into_iter()
        .map(|task| format!("{} \"{}\"", task.id(), task.title().as_str()))
        .collect();
    if open.is_empty() {
        return Ok(());
    }
    Err(AppError::Conflict(format!(
        "several tasks are open; name one with `task`: {}",
        open.join(", ")
    )))
}
