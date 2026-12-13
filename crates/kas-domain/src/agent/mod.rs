//! Agent aggregate and related enums.

mod status;

pub use status::{AgentCommand, AgentStatus};

use crate::{
    AgentId, AgentName, DomainError, ModelChoice, ProjectId, RoleName, SessionId, TokenUsage,
};
use serde::{Deserialize, Serialize};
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    worktree_path: Option<PathBuf>,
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
            worktree_path: None,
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

    /// Worktree path, if assigned.
    #[must_use]
    pub fn worktree_path(&self) -> Option<&PathBuf> {
        self.worktree_path.as_ref()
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

    /// Sets the worktree path.
    pub fn set_worktree(&mut self, path: PathBuf) {
        self.worktree_path = Some(path);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentName, ModelId, ProjectId, ProviderId, RoleName};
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
}
