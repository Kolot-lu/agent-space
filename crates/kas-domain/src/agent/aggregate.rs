//! Agent aggregate: identity, lifecycle and serde.

use super::{AgentCommand, AgentKind, AgentStatus, AgentWorkspace, PermissionMode};
use crate::{
    AgentId, AgentName, ContextUsage, DomainError, ModelChoice, ProjectId, RepoId, RoleName,
    SessionId, TokenUsage,
};
use serde::de::{self, MapAccess, Visitor};
use serde::ser::SerializeStruct;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::path::PathBuf;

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
    context_usage: Option<ContextUsage>,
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
            context_usage: None,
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

    /// Latest context window occupancy, if the provider reported one.
    #[must_use]
    pub fn context_usage(&self) -> Option<ContextUsage> {
        self.context_usage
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

    /// Stores the latest context window occupancy (not billed usage).
    pub fn set_context_usage(&mut self, usage: ContextUsage) {
        self.context_usage = Some(usage);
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
        let len = 11 + usize::from(self.context_usage.is_some());
        let mut state = serializer.serialize_struct("Agent", len)?;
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
        if let Some(context) = &self.context_usage {
            state.serialize_field("context_usage", context)?;
        }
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
            ContextUsage,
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
                let mut context_usage: Option<Option<ContextUsage>> = None;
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
                        Field::ContextUsage => context_usage = Some(map.next_value()?),
                    }
                }
                let workspace = workspace.flatten().or_else(|| {
                    worktree_path.flatten().map(|cwd| AgentWorkspace::Worktree {
                        cwd,
                        repo: RepoId::from_uuid(uuid::Uuid::nil()),
                        others: Vec::new(),
                        read_only: Vec::new(),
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
                    context_usage: context_usage.flatten(),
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
            "context_usage",
        ];
        deserializer.deserialize_struct("Agent", FIELDS, AgentVisitor)
    }
}
