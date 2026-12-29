//! Persistence ports for domain aggregates.

use crate::AppResult;
use kas_domain::{
    Agent, AgentId, AgentName, DomainError, Message, MessageId, PermissionRequest,
    PermissionRequestId, Project, ProjectId, ProjectIdentity, Task, TaskId,
};

/// A change to a stored agent, run by [`AgentRepo::update`] inside the store.
pub type AgentChange = Box<dyn FnOnce(&mut Agent) -> Result<(), DomainError> + Send>;

/// One-step undo store for coordinator identity edits.
#[async_trait::async_trait]
pub trait ProjectIdentityUndoRepo: Send + Sync {
    /// Upserts the previous identity for a project (replaces any existing record).
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, project: ProjectId, previous: &ProjectIdentity) -> AppResult<()>;

    /// Loads and deletes the undo record, if any.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn take(&self, project: ProjectId) -> AppResult<Option<ProjectIdentity>>;

    /// Deletes the undo record without returning it (no-op when missing).
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn clear(&self, project: ProjectId) -> AppResult<()>;
}

/// CRUD store for [`Project`]s.
#[async_trait::async_trait]
pub trait ProjectRepo: Send + Sync {
    /// Loads a project by id; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, id: ProjectId) -> AppResult<Option<Project>>;

    /// Lists all projects ordered by `created_at`, then id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list(&self) -> AppResult<Vec<Project>>;

    /// Upserts a project by id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, project: &Project) -> AppResult<()>;

    /// Deletes a project by id.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the id is missing, or storage failures.
    async fn delete(&self, id: ProjectId) -> AppResult<()>;

    /// Deletes agent events, permission requests, agents, tasks, and messages for the project,
    /// then the project row (settings and identity-undo cascade with it). Prefer this over
    /// looping single-row deletes when removing a project.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the project is missing, or storage failures.
    async fn delete_data(&self, id: ProjectId) -> AppResult<()>;
}

/// CRUD store for [`Agent`]s.
#[async_trait::async_trait]
pub trait AgentRepo: Send + Sync {
    /// Loads an agent by id; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, id: AgentId) -> AppResult<Option<Agent>>;

    /// Lists the agents of a project ordered by name, without removed ones.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_by_project(&self, project: ProjectId) -> AppResult<Vec<Agent>>;

    /// Lists every agent the project ever had, removed ones included, ordered by name. For names
    /// of past agents, usage totals and checkouts left on disk.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_all_by_project(&self, project: ProjectId) -> AppResult<Vec<Agent>>;

    /// Finds an agent by project and name. A removed agent is not found by name.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn find_by_name(&self, project: ProjectId, name: &AgentName) -> AppResult<Option<Agent>>;

    /// Upserts an agent by id.
    ///
    /// # Errors
    /// Returns [`crate::AppError::AlreadyExists`] when another agent in the same project already
    /// uses the same name, or storage failures.
    async fn save(&self, agent: &Agent) -> AppResult<()>;

    /// Loads an agent, applies `change` and stores the result in one step, so that no other
    /// write comes between. Returns the stored agent. Use it for every change of an agent that
    /// exists: a separate load and [`Self::save`] would undo what was stored meanwhile.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the id is missing, the refusal of `change` as
    /// [`crate::AppError::Domain`] (nothing is stored then), and fails like [`Self::save`].
    async fn update(&self, id: AgentId, change: AgentChange) -> AppResult<Agent>;

    /// Deletes an agent by id.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the id is missing, or storage failures.
    async fn delete(&self, id: AgentId) -> AppResult<()>;
}

/// CRUD store for [`Task`]s.
#[async_trait::async_trait]
pub trait TaskRepo: Send + Sync {
    /// Loads a task by id; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, id: TaskId) -> AppResult<Option<Task>>;

    /// Lists tasks of a project ordered by id (UUID v7 ≈ creation order).
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_by_project(&self, project: ProjectId) -> AppResult<Vec<Task>>;

    /// Upserts a task by id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, task: &Task) -> AppResult<()>;

    /// Deletes a task by id.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the id is missing, or storage failures.
    async fn delete(&self, id: TaskId) -> AppResult<()>;
}

/// Store for mailbox [`Message`]s.
#[async_trait::async_trait]
pub trait MessageRepo: Send + Sync {
    /// Loads a message by id; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, id: MessageId) -> AppResult<Option<Message>>;

    /// Upserts a message by id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, message: &Message) -> AppResult<()>;

    /// Messages whose recipient is `Recipient::Agent { id: agent }`, oldest first.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn inbox(&self, agent: AgentId, unread_only: bool) -> AppResult<Vec<Message>>;

    /// Newest `limit` messages of a project, returned oldest first.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_by_project(&self, project: ProjectId, limit: usize) -> AppResult<Vec<Message>>;
}

/// Store for [`PermissionRequest`]s.
#[async_trait::async_trait]
pub trait PermissionRepo: Send + Sync {
    /// Loads a permission request by id; missing ids yield `Ok(None)`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get(&self, id: PermissionRequestId) -> AppResult<Option<PermissionRequest>>;

    /// Upserts a permission request by id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, request: &PermissionRequest) -> AppResult<()>;

    /// Pending requests of the given agents, oldest first.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_pending(&self, agents: &[AgentId]) -> AppResult<Vec<PermissionRequest>>;
}
