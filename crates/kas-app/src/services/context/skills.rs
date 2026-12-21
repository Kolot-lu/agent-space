//! Skills pack section for agents that do not load skills from a worktree folder.

use super::ContextService;
use super::text::{pack_item, pack_section};
use crate::AppResult;
use crate::services::tooling::LaunchSkillRef;
use kas_domain::{PackSection, PackSectionKind, PackSource, Task, TaskStatus};

const LOAD_HINT: &str = "Load a skill with the get_skill tool.";

impl ContextService {
    /// Lists launch skills when they were not copied into a worktree.
    pub(in crate::services::context) async fn skills_section(
        &self,
        task: &Task,
    ) -> AppResult<PackSection> {
        let empty = pack_section(PackSectionKind::Skills, Vec::new());
        let Some(tooling) = self.tooling() else {
            return Ok(empty);
        };
        if self.skills_were_materialized(task).await? {
            return Ok(empty);
        }
        let skills = launch_for_task(tooling.as_ref(), task).await?;
        if skills.is_empty() {
            return Ok(empty);
        }
        Ok(pack_section(
            PackSectionKind::Skills,
            skill_items(task, &skills),
        ))
    }

    async fn skills_were_materialized(&self, task: &Task) -> AppResult<bool> {
        let Some(assignee) = task.assignee() else {
            return Ok(false);
        };
        let Some(agent) = self.deps.agents.get(assignee).await? else {
            return Ok(false);
        };
        let Some(cwd) = agent.workspace().map(kas_domain::AgentWorkspace::cwd) else {
            return Ok(false);
        };
        let project = crate::services::lookup::load_project(&self.deps, task.project_id()).await?;
        if cwd == project.root() {
            return Ok(false);
        }
        Ok(self
            .deps
            .connector
            .providers()
            .into_iter()
            .any(|info| info.id == agent.model().provider && info.skills_dir.is_some()))
    }
}

async fn launch_for_task(
    tooling: &crate::services::ToolingService,
    task: &Task,
) -> AppResult<Vec<LaunchSkillRef>> {
    if matches!(task.status(), TaskStatus::InProgress) {
        return tooling
            .skills_for_launch(task.project_id(), task.role(), task.id())
            .await;
    }
    tooling
        .skills_for_role(task.project_id(), task.role())
        .await
}

fn skill_items(task: &Task, skills: &[LaunchSkillRef]) -> Vec<kas_domain::PackItem> {
    let mut items: Vec<_> = skills
        .iter()
        .map(|skill| {
            pack_item(
                format!("{} — {}", skill.name.as_str(), skill.description),
                PackSource::Task(task.id()),
            )
        })
        .collect();
    items.push(pack_item(LOAD_HINT.to_owned(), PackSource::Task(task.id())));
    items
}
