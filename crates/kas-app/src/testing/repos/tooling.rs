//! In-memory [`ToolingRepo`].

use crate::ports::ToolingRepo;
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{McpServerConfig, McpServerId, ProjectId, Skill, SkillId, TaskId};
use std::collections::HashMap;
use std::sync::Mutex;

/// In-memory MCP server and skill store.
#[derive(Default)]
pub struct FakeToolingRepo {
    servers: Mutex<HashMap<McpServerId, McpServerConfig>>,
    skills: Mutex<HashMap<SkillId, Skill>>,
    task_skills: Mutex<HashMap<TaskId, Vec<SkillId>>>,
}

impl FakeToolingRepo {
    /// Empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Drops servers and project skills of `project`. Global skills stay.
    pub fn delete_by_project(&self, project: ProjectId) {
        lock(&self.servers).retain(|_, server| server.project() != project);
        lock(&self.skills).retain(|_, skill| skill.project() != Some(project));
    }

    /// Drops skill attachments of the given tasks.
    pub fn delete_tasks(&self, tasks: &[TaskId]) {
        let mut rows = lock(&self.task_skills);
        for task in tasks {
            rows.remove(task);
        }
    }
}

fn name_taken<'a, Id, Row, Name, Scope>(
    rows: impl IntoIterator<Item = &'a Row>,
    id: &Id,
    scope: &Scope,
    name: &Name,
    row_id: impl Fn(&Row) -> Id,
    row_scope: impl Fn(&Row) -> Scope,
    row_name: impl Fn(&Row) -> &Name,
) -> bool
where
    Id: Eq,
    Name: Eq + ?Sized + 'a,
    Scope: Eq,
    Row: 'a,
{
    rows.into_iter()
        .any(|row| row_id(row) != *id && row_scope(row) == *scope && row_name(row) == name)
}

#[async_trait::async_trait]
impl ToolingRepo for FakeToolingRepo {
    async fn list_servers(&self, project: ProjectId) -> AppResult<Vec<McpServerConfig>> {
        let mut items: Vec<_> = lock(&self.servers)
            .values()
            .filter(|server| server.project() == project)
            .cloned()
            .collect();
        items.sort_by(|left, right| left.name().cmp(right.name()));
        Ok(items)
    }

    async fn get_server(&self, id: McpServerId) -> AppResult<Option<McpServerConfig>> {
        Ok(lock(&self.servers).get(&id).cloned())
    }

    async fn save_server(&self, server: &McpServerConfig) -> AppResult<()> {
        let mut rows = lock(&self.servers);
        if name_taken(
            rows.values(),
            &server.id(),
            &server.project(),
            server.name(),
            McpServerConfig::id,
            McpServerConfig::project,
            McpServerConfig::name,
        ) {
            return Err(AppError::AlreadyExists {
                entity: "mcp server",
                id: server.name().to_string(),
            });
        }
        rows.insert(server.id(), server.clone());
        Ok(())
    }

    async fn delete_server(&self, id: McpServerId) -> AppResult<()> {
        lock(&self.servers).remove(&id);
        Ok(())
    }

    async fn list_skills(&self, project: Option<ProjectId>) -> AppResult<Vec<Skill>> {
        let mut items: Vec<_> = lock(&self.skills)
            .values()
            .filter(|skill| skill.project() == project)
            .cloned()
            .collect();
        items.sort_by(|left, right| left.name().cmp(right.name()));
        Ok(items)
    }

    async fn get_skill(&self, id: SkillId) -> AppResult<Option<Skill>> {
        Ok(lock(&self.skills).get(&id).cloned())
    }

    async fn save_skill(&self, skill: &Skill) -> AppResult<()> {
        let mut rows = lock(&self.skills);
        if name_taken(
            rows.values(),
            &skill.id(),
            &skill.project(),
            skill.name(),
            Skill::id,
            Skill::project,
            Skill::name,
        ) {
            return Err(AppError::AlreadyExists {
                entity: "skill",
                id: skill.name().to_string(),
            });
        }
        rows.insert(skill.id(), skill.clone());
        Ok(())
    }

    async fn delete_skill(&self, id: SkillId) -> AppResult<()> {
        lock(&self.skills).remove(&id);
        lock(&self.task_skills)
            .values_mut()
            .for_each(|skills| skills.retain(|skill| *skill != id));
        Ok(())
    }

    async fn task_skills(&self, task: TaskId) -> AppResult<Vec<SkillId>> {
        Ok(lock(&self.task_skills)
            .get(&task)
            .cloned()
            .unwrap_or_default())
    }

    async fn set_task_skills(&self, task: TaskId, skills: Vec<SkillId>) -> AppResult<()> {
        lock(&self.task_skills).insert(task, skills);
        Ok(())
    }
}
