//! A turn started by a message about a task moves that task to in progress.

use super::AgentService;
use crate::AppResult;
use kas_domain::{AgentId, TaskStatus};

impl AgentService {
    /// Starts the todo task of `agent` that `text` is about (its id appears in the text), when
    /// the agent has no task in progress already and exactly one of its todo tasks is named.
    /// A failure is logged: the prompt itself was delivered.
    pub(super) async fn start_task_named_in(&self, agent: AgentId, text: &str) {
        if let Err(err) = self.try_start_task_named_in(agent, text).await {
            tracing::warn!(agent_id = %agent, %err, "starting the task named in a prompt failed");
        }
    }

    async fn try_start_task_named_in(&self, agent: AgentId, text: &str) -> AppResult<()> {
        let loaded = self.load_agent(agent).await?;
        let tasks = self.deps.tasks.list_by_project(loaded.project_id()).await?;
        let mine = || tasks.iter().filter(|task| task.assignee() == Some(agent));
        if mine().any(|task| matches!(task.status(), TaskStatus::InProgress)) {
            return Ok(());
        }
        let mut named = mine().filter(|task| {
            matches!(task.status(), TaskStatus::Todo)
                && task.cancellation().is_none()
                && text.contains(&task.id().to_string())
        });
        let (Some(task), None) = (named.next(), named.next()) else {
            return Ok(());
        };
        let started = crate::services::task::start_todo(&self.deps, task.clone()).await?;
        self.refresh_launch_skills(started.assignee().unwrap_or(agent))
            .await;
        Ok(())
    }
}
