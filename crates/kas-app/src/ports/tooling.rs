//! Persistence for project MCP servers, skills and task skill attachments.

use crate::AppResult;
use kas_domain::{McpServerConfig, McpServerId, ProjectId, Skill, SkillId, TaskId};

/// Persistence for MCP servers, skills and per-task skill lists.
#[async_trait::async_trait]
pub trait ToolingRepo: Send + Sync {
    /// Servers of `project`, ordered by name.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_servers(&self, project: ProjectId) -> AppResult<Vec<McpServerConfig>>;

    /// Loads a server by id; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get_server(&self, id: McpServerId) -> AppResult<Option<McpServerConfig>>;

    /// Upserts a server by id. The name must be unique in the project.
    ///
    /// # Errors
    /// [`crate::AppError::AlreadyExists`] when another server in the same project has the name.
    async fn save_server(&self, server: &McpServerConfig) -> AppResult<()>;

    /// Deletes a server. Missing ids succeed.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn delete_server(&self, id: McpServerId) -> AppResult<()>;

    /// Skills in one scope: `None` is the global library, `Some` is that project only.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_skills(&self, project: Option<ProjectId>) -> AppResult<Vec<Skill>>;

    /// Loads a skill by id; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get_skill(&self, id: SkillId) -> AppResult<Option<Skill>>;

    /// Upserts a skill by id. The name must be unique in its scope.
    ///
    /// # Errors
    /// [`crate::AppError::AlreadyExists`] when another skill in the same scope has the name.
    async fn save_skill(&self, skill: &Skill) -> AppResult<()>;

    /// Deletes a skill. Missing ids succeed.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn delete_skill(&self, id: SkillId) -> AppResult<()>;

    /// Skill ids attached to `task`, in stored order.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn task_skills(&self, task: TaskId) -> AppResult<Vec<SkillId>>;

    /// Replaces the skill list of `task`, keeping the given order.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn set_task_skills(&self, task: TaskId, skills: Vec<SkillId>) -> AppResult<()>;
}
