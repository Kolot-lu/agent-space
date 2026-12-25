//! Spawning a new agent, optionally with its first turn reserved for the spawner's prompt.

use super::AgentService;
use super::wake::Admission;
use crate::ports::{ProviderAvailability, QueuedKind};
use crate::{AppResult, provider_not_supported_yet};
use kas_domain::{
    Agent, AgentCommand, AgentId, AgentKind, AgentName, ModelChoice, PermissionMode, ProjectId,
    RoleName,
};

/// What the caller asked for; the id is assigned once the spawn checks pass.
pub(super) struct Draft {
    pub(super) name: AgentName,
    pub(super) role: RoleName,
    pub(super) kind: AgentKind,
    pub(super) model: ModelChoice,
    pub(super) permission_mode: PermissionMode,
}

impl AgentService {
    /// Like [`Self::spawn`], but the new agent is saved with its first turn already started
    /// ([`kas_domain::AgentStatus::Running`]) when it does not have to queue. Nothing else can
    /// prompt it in between: mailbox notes wait until that turn finishes. The caller must send
    /// the first prompt right away with [`Self::send_input`].
    ///
    /// # Errors
    /// Same as [`Self::spawn`].
    pub async fn spawn_reserved(
        &self,
        project: ProjectId,
        name: AgentName,
        role: RoleName,
        kind: AgentKind,
        model: ModelChoice,
        permission_mode: PermissionMode,
    ) -> AppResult<Agent> {
        let draft = Draft {
            name,
            role,
            kind,
            model,
            permission_mode,
        };
        self.spawn_agent(project, draft, true).await
    }

    /// Shared body of [`Self::spawn`] and [`Self::spawn_reserved`].
    pub(super) async fn spawn_agent(
        &self,
        project: ProjectId,
        draft: Draft,
        reserve_first_turn: bool,
    ) -> AppResult<Agent> {
        self.refuse_while_draining(None)?;
        if let Some(info) = self
            .deps
            .connector
            .providers()
            .iter()
            .find(|info| info.id == draft.model.provider)
            && info.availability == ProviderAvailability::Planned
        {
            return Err(provider_not_supported_yet(&draft.model.provider));
        }
        let project_entity = self.load_project(project).await?;
        if let Some(usage) = self.usage() {
            usage
                .ensure_spawn_allowed(project, draft.role.clone(), None)
                .await?;
        }
        let id = AgentId::from_uuid(self.deps.ids.next_uuid());
        let mut agent = Agent::new(
            id,
            project,
            draft.name,
            draft.role,
            draft.kind,
            draft.model,
            draft.permission_mode,
        );
        let (workspace, cwd, warning) = self
            .resolve_spawn_workspace(&project_entity, agent.name(), agent.role())
            .await?;
        agent.set_workspace(workspace);
        self.remember_spawn_warning(agent.id(), warning);
        if let Admission::Queued(_) = self
            .admit(&agent, QueuedKind::Spawn, false, None, true)
            .await?
        {
            return self.save_agent(agent).await;
        }
        agent.apply(AgentCommand::Start)?;
        let attached = self.attach_live_session(&mut agent, cwd, None).await;
        super::lock(&self.slots).release(id);
        self.publish_slots();
        attached?;
        if reserve_first_turn {
            agent.apply(AgentCommand::TurnStarted)?;
        }
        self.save_agent(agent).await
    }
}
