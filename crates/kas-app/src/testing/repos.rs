//! In-memory repository fakes shared by port suites and unit tests.

use crate::ports::{
    AgentRepo, MessageRepo, PermissionRepo, ProjectRepo, SettingsRepo, StoredSettings, TaskRepo,
};
use crate::testing::util::{lock, sort_by_created_then_id};
use crate::{AppError, AppResult};
use kas_domain::{
    Agent, AgentId, AgentName, Message, MessageId, ModelChoice, ModelDefaults, PermissionRequest,
    PermissionRequestId, PermissionStatus, Project, ProjectId, Recipient, RoleName, Task, TaskId,
};
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

struct Table<K, V> {
    map: HashMap<K, V>,
}
impl<K, V> Default for Table<K, V> {
    fn default() -> Self {
        Self {
            map: HashMap::new(),
        }
    }
}
impl<K, V> Table<K, V>
where
    K: Eq + Hash,
    V: Clone,
{
    fn get(&self, key: &K) -> Option<V> {
        self.map.get(key).cloned()
    }
    fn upsert(&mut self, key: K, value: V) {
        self.map.insert(key, value);
    }
    fn remove(&mut self, key: &K) -> Option<V> {
        self.map.remove(key)
    }
    fn values(&self) -> impl Iterator<Item = &V> {
        self.map.values()
    }
}

fn not_found(entity: &'static str, id: &impl ToString) -> AppError {
    AppError::NotFound {
        entity,
        id: id.to_string(),
    }
}

/// In-memory [`ProjectRepo`].
#[derive(Default)]
pub struct InMemoryProjectRepo {
    table: Mutex<Table<ProjectId, Project>>,
}

impl InMemoryProjectRepo {
    /// Empty project store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl ProjectRepo for InMemoryProjectRepo {
    async fn get(&self, id: ProjectId) -> AppResult<Option<Project>> {
        Ok(lock(&self.table).get(&id))
    }

    async fn list(&self) -> AppResult<Vec<Project>> {
        let table = lock(&self.table);
        let mut projects: Vec<Project> = table.values().cloned().collect();
        sort_by_created_then_id(&mut projects, Project::created_at, Project::id);
        Ok(projects)
    }

    async fn save(&self, project: &Project) -> AppResult<()> {
        lock(&self.table).upsert(project.id(), project.clone());
        Ok(())
    }

    async fn delete(&self, id: ProjectId) -> AppResult<()> {
        lock(&self.table)
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| not_found("project", &id))
    }
}

/// In-memory [`AgentRepo`].
#[derive(Default)]
pub struct InMemoryAgentRepo {
    table: Mutex<Table<AgentId, Agent>>,
}

impl InMemoryAgentRepo {
    /// Empty agent store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl AgentRepo for InMemoryAgentRepo {
    async fn get(&self, id: AgentId) -> AppResult<Option<Agent>> {
        Ok(lock(&self.table).get(&id))
    }

    async fn list_by_project(&self, project: ProjectId) -> AppResult<Vec<Agent>> {
        let table = lock(&self.table);
        let mut agents: Vec<Agent> = table
            .values()
            .filter(|agent| agent.project_id() == project)
            .cloned()
            .collect();
        agents.sort_by(|left, right| left.name().cmp(right.name()));
        Ok(agents)
    }

    async fn find_by_name(&self, project: ProjectId, name: &AgentName) -> AppResult<Option<Agent>> {
        Ok(lock(&self.table)
            .values()
            .find(|agent| agent.project_id() == project && agent.name() == name)
            .cloned())
    }

    async fn save(&self, agent: &Agent) -> AppResult<()> {
        let mut table = lock(&self.table);
        if let Some(existing) = table.values().find(|other| {
            other.project_id() == agent.project_id()
                && other.name() == agent.name()
                && other.id() != agent.id()
        }) {
            return Err(AppError::AlreadyExists {
                entity: "agent",
                id: existing.id().to_string(),
            });
        }
        table.upsert(agent.id(), agent.clone());
        Ok(())
    }

    async fn delete(&self, id: AgentId) -> AppResult<()> {
        lock(&self.table)
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| not_found("agent", &id))
    }
}

/// In-memory [`TaskRepo`].
#[derive(Default)]
pub struct InMemoryTaskRepo {
    table: Mutex<Table<TaskId, Task>>,
}

impl InMemoryTaskRepo {
    /// Empty task store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl TaskRepo for InMemoryTaskRepo {
    async fn get(&self, id: TaskId) -> AppResult<Option<Task>> {
        Ok(lock(&self.table).get(&id))
    }

    async fn list_by_project(&self, project: ProjectId) -> AppResult<Vec<Task>> {
        let table = lock(&self.table);
        let mut tasks: Vec<Task> = table
            .values()
            .filter(|task| task.project_id() == project)
            .cloned()
            .collect();
        tasks.sort_by_key(Task::id);
        Ok(tasks)
    }

    async fn save(&self, task: &Task) -> AppResult<()> {
        lock(&self.table).upsert(task.id(), task.clone());
        Ok(())
    }

    async fn delete(&self, id: TaskId) -> AppResult<()> {
        lock(&self.table)
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| not_found("task", &id))
    }
}

/// In-memory [`MessageRepo`].
#[derive(Default)]
pub struct InMemoryMessageRepo {
    table: Mutex<Table<MessageId, Message>>,
}

impl InMemoryMessageRepo {
    /// Empty message store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl MessageRepo for InMemoryMessageRepo {
    async fn get(&self, id: MessageId) -> AppResult<Option<Message>> {
        Ok(lock(&self.table).get(&id))
    }

    async fn save(&self, message: &Message) -> AppResult<()> {
        lock(&self.table).upsert(message.id(), message.clone());
        Ok(())
    }

    async fn inbox(&self, agent: AgentId, unread_only: bool) -> AppResult<Vec<Message>> {
        let table = lock(&self.table);
        let mut messages: Vec<Message> = table
            .values()
            .filter(|message| {
                matches!(message.to(), Recipient::Agent { id } if *id == agent)
                    && (!unread_only || message.read_at().is_none())
            })
            .cloned()
            .collect();
        sort_by_created_then_id(&mut messages, Message::created_at, Message::id);
        Ok(messages)
    }

    async fn list_by_project(&self, project: ProjectId, limit: usize) -> AppResult<Vec<Message>> {
        let table = lock(&self.table);
        let mut messages: Vec<Message> = table
            .values()
            .filter(|message| message.project_id() == project)
            .cloned()
            .collect();
        messages.sort_by(|left, right| {
            right
                .created_at()
                .cmp(&left.created_at())
                .then_with(|| right.id().cmp(&left.id()))
        });
        messages.truncate(limit);
        messages.reverse();
        Ok(messages)
    }
}

/// In-memory [`PermissionRepo`].
#[derive(Default)]
pub struct InMemoryPermissionRepo {
    table: Mutex<Table<PermissionRequestId, PermissionRequest>>,
}

impl InMemoryPermissionRepo {
    /// Empty permission store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl PermissionRepo for InMemoryPermissionRepo {
    async fn get(&self, id: PermissionRequestId) -> AppResult<Option<PermissionRequest>> {
        Ok(lock(&self.table).get(&id))
    }

    async fn save(&self, request: &PermissionRequest) -> AppResult<()> {
        lock(&self.table).upsert(request.id(), request.clone());
        Ok(())
    }

    async fn list_pending(&self, agents: &[AgentId]) -> AppResult<Vec<PermissionRequest>> {
        let table = lock(&self.table);
        let mut pending: Vec<PermissionRequest> = table
            .values()
            .filter(|request| {
                matches!(request.status(), PermissionStatus::Pending)
                    && agents.contains(&request.agent_id())
            })
            .cloned()
            .collect();
        sort_by_created_then_id(
            &mut pending,
            PermissionRequest::created_at,
            PermissionRequest::id,
        );
        Ok(pending)
    }
}

/// In-memory [`SettingsRepo`].
#[derive(Default)]
pub struct FakeSettingsRepo {
    state: Mutex<SettingsTables>,
    fail_writes: AtomicBool,
}

#[derive(Default)]
struct SettingsTables {
    global: Option<ModelDefaults>,
    projects: HashMap<ProjectId, ModelDefaults>,
    roles: HashMap<(ProjectId, RoleName), ModelChoice>,
    last_used: HashMap<ProjectId, ModelChoice>,
}

impl FakeSettingsRepo {
    /// Empty settings store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// When `true`, every write returns [`AppError::Storage`].
    pub fn set_fail_writes(&self, fail: bool) {
        self.fail_writes.store(fail, Ordering::SeqCst);
    }

    fn fail_if_needed(&self) -> AppResult<()> {
        if self.fail_writes.load(Ordering::SeqCst) {
            return Err(AppError::Storage("forced write failure".into()));
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl SettingsRepo for FakeSettingsRepo {
    async fn load(&self) -> AppResult<StoredSettings> {
        let state = lock(&self.state);
        Ok(StoredSettings {
            global: state.global.clone(),
            projects: state
                .projects
                .iter()
                .map(|(id, defaults)| (*id, defaults.clone()))
                .collect(),
            roles: state
                .roles
                .iter()
                .map(|((id, role), choice)| (*id, role.clone(), choice.clone()))
                .collect(),
            last_used: state
                .last_used
                .iter()
                .map(|(id, choice)| (*id, choice.clone()))
                .collect(),
        })
    }

    async fn save_global(&self, defaults: &ModelDefaults) -> AppResult<()> {
        self.fail_if_needed()?;
        lock(&self.state).global = Some(defaults.clone());
        Ok(())
    }

    async fn save_project(
        &self,
        project: ProjectId,
        defaults: Option<&ModelDefaults>,
    ) -> AppResult<()> {
        self.fail_if_needed()?;
        let mut state = lock(&self.state);
        match defaults {
            Some(value) => {
                state.projects.insert(project, value.clone());
            }
            None => {
                state.projects.remove(&project);
            }
        }
        Ok(())
    }

    async fn save_role(
        &self,
        project: ProjectId,
        role: &RoleName,
        choice: Option<&ModelChoice>,
    ) -> AppResult<()> {
        self.fail_if_needed()?;
        let mut state = lock(&self.state);
        let key = (project, role.clone());
        match choice {
            Some(value) => {
                state.roles.insert(key, value.clone());
            }
            None => {
                state.roles.remove(&key);
            }
        }
        Ok(())
    }

    async fn save_last_used(&self, project: ProjectId, choice: &ModelChoice) -> AppResult<()> {
        self.fail_if_needed()?;
        lock(&self.state).last_used.insert(project, choice.clone());
        Ok(())
    }
}
