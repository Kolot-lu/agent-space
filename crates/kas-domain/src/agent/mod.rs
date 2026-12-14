//! Agent aggregate and related enums.

mod status;
mod workspace;

pub use status::{AgentCommand, AgentStatus};
pub use workspace::AgentWorkspace;

use crate::{
    AgentId, AgentName, DomainError, ModelChoice, ProjectId, RepoId, RoleName, SessionId,
    TokenUsage,
};
use serde::de::{self, MapAccess, Visitor};
use serde::ser::SerializeStruct;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::path::PathBuf;

/// Whether the agent coordinates work or executes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    /// Coordinates other agents and plans work.
    Coordinator,
    /// Executes assigned tasks.
    Worker,
}

/// How tool permission prompts are handled for the agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionMode {
    /// Every permission requires an explicit answer.
    Manual,
    /// File edits are accepted automatically; other tools still ask.
    AcceptEdits,
    /// Tools run without interactive prompts.
    Auto,
}

/// An agent bound to a project, model and lifecycle status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    id: AgentId,
    project_id: ProjectId,
    name: AgentName,
    role: RoleName,
    kind: AgentKind,
    model: ModelChoice,
    permission_mode: PermissionMode,
    status: AgentStatus,
    session_id: Option<SessionId>,
    workspace: Option<AgentWorkspace>,
    token_usage: TokenUsage,
}

impl Agent {
    /// Creates an agent in [`AgentStatus::Created`] with empty session and usage.
    #[must_use]
    pub fn new(
        id: AgentId,
        project_id: ProjectId,
        name: AgentName,
        role: RoleName,
        kind: AgentKind,
        model: ModelChoice,
        permission_mode: PermissionMode,
    ) -> Self {
        Self {
            id,
            project_id,
            name,
            role,
            kind,
            model,
            permission_mode,
            status: AgentStatus::Created,
            session_id: None,
            workspace: None,
            token_usage: TokenUsage::default(),
        }
    }

    /// Agent identifier.
    #[must_use]
    pub fn id(&self) -> AgentId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub fn project_id(&self) -> ProjectId {
        self.project_id
    }

    /// Agent name slug.
    #[must_use]
    pub fn name(&self) -> &AgentName {
        &self.name
    }

    /// Role slug.
    #[must_use]
    pub fn role(&self) -> &RoleName {
        &self.role
    }

    /// Coordinator or worker.
    #[must_use]
    pub fn kind(&self) -> AgentKind {
        self.kind
    }

    /// Selected model.
    #[must_use]
    pub fn model(&self) -> &ModelChoice {
        &self.model
    }

    /// Permission handling mode.
    #[must_use]
    pub fn permission_mode(&self) -> PermissionMode {
        self.permission_mode
    }

    /// Current lifecycle status.
    #[must_use]
    pub fn status(&self) -> &AgentStatus {
        &self.status
    }

    /// Provider session id, if established.
    #[must_use]
    pub fn session_id(&self) -> Option<&SessionId> {
        self.session_id.as_ref()
    }

    /// Workspace, if assigned.
    #[must_use]
    pub fn workspace(&self) -> Option<&AgentWorkspace> {
        self.workspace.as_ref()
    }

    /// Accumulated token usage.
    #[must_use]
    pub fn token_usage(&self) -> TokenUsage {
        self.token_usage
    }

    /// Applies a lifecycle command; leaves status unchanged on error.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidTransition`] when the command is not allowed.
    pub fn apply(&mut self, command: AgentCommand) -> Result<(), DomainError> {
        self.status = self.status.transition(command)?;
        Ok(())
    }

    /// Sets the provider session id.
    pub fn set_session(&mut self, session_id: SessionId) {
        self.session_id = Some(session_id);
    }

    /// Sets the agent workspace.
    pub fn set_workspace(&mut self, workspace: AgentWorkspace) {
        self.workspace = Some(workspace);
    }

    /// Adds usage with saturating field-wise addition.
    pub fn record_usage(&mut self, usage: TokenUsage) {
        self.token_usage += usage;
    }

    /// Replaces the model selection.
    pub fn set_model(&mut self, model: ModelChoice) {
        self.model = model;
    }

    /// Changes how this agent's permission requests are handled from now on.
    pub fn set_permission_mode(&mut self, mode: PermissionMode) {
        self.permission_mode = mode;
    }
}

impl Serialize for Agent {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_struct("Agent", 11)?;
        state.serialize_field("id", &self.id)?;
        state.serialize_field("project_id", &self.project_id)?;
        state.serialize_field("name", &self.name)?;
        state.serialize_field("role", &self.role)?;
        state.serialize_field("kind", &self.kind)?;
        state.serialize_field("model", &self.model)?;
        state.serialize_field("permission_mode", &self.permission_mode)?;
        state.serialize_field("status", &self.status)?;
        state.serialize_field("session_id", &self.session_id)?;
        state.serialize_field("workspace", &self.workspace)?;
        state.serialize_field("token_usage", &self.token_usage)?;
        state.end()
    }
}

impl<'de> Deserialize<'de> for Agent {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(field_identifier, rename_all = "snake_case")]
        enum Field {
            Id,
            ProjectId,
            Name,
            Role,
            Kind,
            Model,
            PermissionMode,
            Status,
            SessionId,
            Workspace,
            WorktreePath,
            TokenUsage,
        }

        struct AgentVisitor;

        impl<'de> Visitor<'de> for AgentVisitor {
            type Value = Agent;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("struct Agent")
            }

            fn visit_map<V>(self, mut map: V) -> Result<Agent, V::Error>
            where
                V: MapAccess<'de>,
            {
                let mut id = None;
                let mut project_id = None;
                let mut name = None;
                let mut role = None;
                let mut kind = None;
                let mut model = None;
                let mut permission_mode = None;
                let mut status = None;
                let mut session_id = None;
                let mut workspace: Option<Option<AgentWorkspace>> = None;
                let mut worktree_path: Option<Option<PathBuf>> = None;
                let mut token_usage = None;
                while let Some(key) = map.next_key()? {
                    match key {
                        Field::Id => id = Some(map.next_value()?),
                        Field::ProjectId => project_id = Some(map.next_value()?),
                        Field::Name => name = Some(map.next_value()?),
                        Field::Role => role = Some(map.next_value()?),
                        Field::Kind => kind = Some(map.next_value()?),
                        Field::Model => model = Some(map.next_value()?),
                        Field::PermissionMode => permission_mode = Some(map.next_value()?),
                        Field::Status => status = Some(map.next_value()?),
                        Field::SessionId => session_id = Some(map.next_value()?),
                        Field::Workspace => workspace = Some(map.next_value()?),
                        Field::WorktreePath => worktree_path = Some(map.next_value()?),
                        Field::TokenUsage => token_usage = Some(map.next_value()?),
                    }
                }
                let workspace = workspace.flatten().or_else(|| {
                    worktree_path.flatten().map(|cwd| AgentWorkspace::Worktree {
                        cwd,
                        repo: RepoId::from_uuid(uuid::Uuid::nil()),
                    })
                });
                Ok(Agent {
                    id: id.ok_or_else(|| de::Error::missing_field("id"))?,
                    project_id: project_id.ok_or_else(|| de::Error::missing_field("project_id"))?,
                    name: name.ok_or_else(|| de::Error::missing_field("name"))?,
                    role: role.ok_or_else(|| de::Error::missing_field("role"))?,
                    kind: kind.ok_or_else(|| de::Error::missing_field("kind"))?,
                    model: model.ok_or_else(|| de::Error::missing_field("model"))?,
                    permission_mode: permission_mode
                        .ok_or_else(|| de::Error::missing_field("permission_mode"))?,
                    status: status.ok_or_else(|| de::Error::missing_field("status"))?,
                    session_id: session_id.flatten(),
                    workspace,
                    token_usage: token_usage
                        .ok_or_else(|| de::Error::missing_field("token_usage"))?,
                })
            }
        }

        const FIELDS: &[&str] = &[
            "id",
            "project_id",
            "name",
            "role",
            "kind",
            "model",
            "permission_mode",
            "status",
            "session_id",
            "workspace",
            "worktree_path",
            "token_usage",
        ];
        deserializer.deserialize_struct("Agent", FIELDS, AgentVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentName, ModelId, ProjectId, ProviderId, RoleName};
    use std::path::Path;
    use uuid::Uuid;

    fn sample_agent(mode: PermissionMode) -> Agent {
        let model = ModelChoice {
            provider: ProviderId::new("claude").unwrap(),
            model: ModelId::new("opus").unwrap(),
            reasoning_effort: None,
        };
        Agent::new(
            AgentId::from_uuid(Uuid::nil()),
            ProjectId::from_uuid(Uuid::nil()),
            AgentName::new("worker").unwrap(),
            RoleName::new("core").unwrap(),
            AgentKind::Worker,
            model,
            mode,
        )
    }

    #[test]
    fn apply_leaves_status_unchanged_on_error() {
        let mut agent = sample_agent(PermissionMode::Manual);
        assert!(agent.apply(AgentCommand::TurnStarted).is_err());
        assert_eq!(agent.status().name(), "created");
    }

    #[test]
    fn set_permission_mode_updates_mode() {
        let mut agent = sample_agent(PermissionMode::Manual);
        assert_eq!(agent.permission_mode(), PermissionMode::Manual);
        agent.set_permission_mode(PermissionMode::Auto);
        assert_eq!(agent.permission_mode(), PermissionMode::Auto);
        agent.set_permission_mode(PermissionMode::AcceptEdits);
        assert_eq!(agent.permission_mode(), PermissionMode::AcceptEdits);
    }

    #[test]
    fn deserializes_legacy_worktree_path() {
        let mut agent = sample_agent(PermissionMode::Manual);
        agent.set_workspace(AgentWorkspace::Worktree {
            cwd: PathBuf::from("/old"),
            repo: RepoId::from_uuid(Uuid::from_u128(1)),
        });
        let mut value = serde_json::to_value(&agent).unwrap();
        let obj = value.as_object_mut().unwrap();
        obj.remove("workspace");
        obj.insert(
            "worktree_path".into(),
            serde_json::Value::String("/legacy".into()),
        );
        let loaded: Agent = serde_json::from_value(value).unwrap();
        let workspace = loaded.workspace().unwrap();
        assert_eq!(workspace.cwd(), Path::new("/legacy"));
        assert!(matches!(workspace, AgentWorkspace::Worktree { .. }));
    }
}
