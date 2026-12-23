//! Spawn, restart, send-input, stop and crash recovery.

use super::AgentService;
use super::wake::{Admission, needs_start};
use crate::ports::{
    McpToolset, MessageDeliverer, PromptDelivery, PromptInput, ProviderAvailability, QueuedKind,
};
use crate::{AppError, AppResult, ProjectScope, provider_not_supported_yet};
use kas_domain::{
    Agent, AgentCommand, AgentEventKind, AgentId, AgentKind, AgentName, AgentStatus, ModelChoice,
    PermissionMode, ProjectId, RoleName,
};

impl AgentService {
    /// Creates an agent, workspace and live session, ending in [`AgentStatus::Idle`].
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] for a missing project, [`AppError::Domain`] on bad
    /// transitions, [`AppError::Validation`] when worktrees mode has no committed repo,
    /// [`AppError::Runtime`] when worktree creation fails, or provider failures.
    #[allow(clippy::too_many_arguments)]
    pub async fn spawn(
        &self,
        project: ProjectId,
        name: AgentName,
        role: RoleName,
        kind: AgentKind,
        model: ModelChoice,
        permission_mode: PermissionMode,
    ) -> AppResult<Agent> {
        self.refuse_while_draining(None)?;
        if let Some(info) = self
            .deps
            .connector
            .providers()
            .iter()
            .find(|info| info.id == model.provider)
            && info.availability == ProviderAvailability::Planned
        {
            return Err(provider_not_supported_yet(&model.provider));
        }
        let project_entity = self.load_project(project).await?;
        if let Some(usage) = self.usage() {
            usage
                .ensure_spawn_allowed(project, role.clone(), None)
                .await?;
        }
        let id = AgentId::from_uuid(self.deps.ids.next_uuid());
        let mut agent = Agent::new(id, project, name, role, kind, model, permission_mode);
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
        self.save_agent(agent).await
    }

    /// Restarts a previously [`AgentStatus::Stopped`] agent that still has a recorded session
    /// id and working directory, issuing fresh MCP credentials and reloading the provider
    /// session when the provider can (a fresh session otherwise, or when the reload fails).
    ///
    /// Used by [`crate::services::CoordinatorService`] to bring a stopped project coordinator
    /// back without creating a new agent row.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the agent is missing, [`AppError::Runtime`] when it
    /// has no recorded session or working directory, [`AppError::Domain`] when it is not
    /// `Stopped`, or provider failures.
    pub async fn restart(&self, id: AgentId) -> AppResult<Agent> {
        self.refuse_while_draining(Some(id))?;
        let mut agent = self.load_agent(id).await?;
        let session_id = agent
            .session_id()
            .cloned()
            .ok_or_else(|| AppError::Runtime(format!("agent `{id}` has no session to resume")))?;
        let cwd = super::wake::agent_cwd(&agent)?;
        agent.apply(AgentCommand::Start)?;
        self.admit(&agent, QueuedKind::Wake, false, None, false)
            .await?;
        let attached = self
            .attach_resuming(&mut agent, cwd, Some(session_id))
            .await;
        super::lock(&self.slots).release(id);
        self.publish_slots();
        attached?;
        let saved = self.save_agent(agent).await?;
        self.post_resume_state(id).await;
        Ok(saved)
    }

    /// Loads an agent by id.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when missing, or storage failures.
    pub async fn get(&self, scope: ProjectScope, id: AgentId) -> AppResult<Agent> {
        self.load_scoped_agent(scope, id).await
    }

    /// Lists agents of a project ordered by name.
    ///
    /// # Errors
    /// Returns storage failures from the agent repository.
    pub async fn list(&self, project: ProjectId) -> AppResult<Vec<Agent>> {
        self.deps.agents.list_by_project(project).await
    }

    /// Prompts the live session; applies [`AgentCommand::TurnStarted`] from Idle/Starting.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the agent or live session is missing,
    /// [`AppError::Domain`] on invalid transitions, or provider failures.
    pub async fn send_input(
        &self,
        scope: ProjectScope,
        id: AgentId,
        text: String,
    ) -> AppResult<PromptDelivery> {
        self.load_scoped_agent(scope, id).await?;
        self.prompt_session(id, PromptInput::text(text), false)
            .await
    }

    /// Prompts the agent's session; an asleep or queued agent is started first (or queued
    /// with the prompt when the cap is full). `user`: the prompt comes from the UI.
    pub(super) async fn prompt_session(
        &self,
        id: AgentId,
        mut input: PromptInput,
        user: bool,
    ) -> AppResult<PromptDelivery> {
        self.refuse_while_draining(Some(id))?;
        let gate = self.liveness.session_lock(id);
        let held = gate.lock().await;
        let mut agent = self.load_agent(id).await?;
        if needs_start(agent.status()) {
            let kind = match agent.status() {
                AgentStatus::Created => QueuedKind::Spawn,
                _ => QueuedKind::Wake,
            };
            let admission = self.admit(&agent, kind, user, Some(input.clone()), true);
            if let Admission::Queued(position) = admission.await? {
                return Ok(PromptDelivery::Queued { position });
            }
            let started = self.start_admitted(agent).await?;
            if started.fresh {
                input = self.with_fresh_context(id, input).await;
            }
            agent = started.agent;
        }
        let session = self.require_session(id)?;
        if matches!(agent.status(), AgentStatus::Idle | AgentStatus::Starting) {
            agent.apply(AgentCommand::TurnStarted)?;
            agent = self.save_agent(agent).await?;
        }
        drop(held);
        let input = self.with_first_repos_line(&agent, input).await?;
        session.prompt(input).await?;
        Ok(PromptDelivery::Sent)
    }

    async fn with_first_repos_line(
        &self,
        agent: &Agent,
        mut input: PromptInput,
    ) -> AppResult<PromptInput> {
        if !self.mark_first_prompt(agent.id()) {
            return Ok(input);
        }
        let Some(workspace) = agent.workspace() else {
            return Ok(input);
        };
        let project = self.load_project(agent.project_id()).await?;
        input.text = super::repos_line::with_repos_line(
            &[
                super::repos_line::repos_line(&project, workspace),
                super::repos_line::read_only_line(&project, workspace, agent.role()),
            ],
            input.text,
        );
        Ok(input)
    }

    fn mark_first_prompt(&self, agent: AgentId) -> bool {
        self.first_prompts
            .lock()
            .is_ok_and(|mut seen| seen.insert(agent))
    }

    /// Closes the live session, stops the agent and removes it from the live map.
    ///
    /// Keeps `session_id` on the agent for a later resume.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`], [`AppError::Domain`], or provider/runtime failures.
    pub async fn stop(&self, scope: ProjectScope, id: AgentId) -> AppResult<Agent> {
        let mut agent = self.load_scoped_agent(scope, id).await?;
        self.dequeue(id);
        let had_session = match self.take_session(id) {
            Some(session) => {
                session.close().await?;
                true
            }
            None => false,
        };
        self.deps.mcp.revoke(id)?;
        agent.apply(AgentCommand::Stop)?;
        self.clear_spawn_warning(id);
        let saved = self.save_agent(agent).await?;
        if let Some(storage) = self.storage() {
            storage.schedule_scan(saved.project_id());
        }
        if had_session {
            self.publish_slots();
            self.pump_queue().await;
        }
        Ok(saved)
    }

    /// Timeline event kinds from the event log, oldest first (newest last).
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the agent is missing, or storage failures.
    pub async fn output(&self, id: AgentId, limit: usize) -> AppResult<Vec<AgentEventKind>> {
        self.load_agent(id).await?;
        let events = self.deps.event_log.tail(id, 0, limit).await?;
        Ok(events.into_iter().map(|event| event.kind).collect())
    }

    /// Events with `seq > after_seq`, ascending, at most `limit`.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the agent is missing, or storage failures.
    pub async fn tail_events(
        &self,
        id: AgentId,
        after_seq: u64,
        limit: usize,
    ) -> AppResult<Vec<kas_domain::AgentEvent>> {
        self.load_agent(id).await?;
        self.deps.event_log.tail(id, after_seq, limit).await
    }
}

#[async_trait::async_trait]
impl MessageDeliverer for AgentService {
    /// Delivers a mailbox digest as a new prompt to the agent's own live session.
    async fn deliver_inbox_prompt(&self, agent: AgentId, body: String) -> AppResult<()> {
        let loaded = self.load_agent(agent).await?;
        self.send_input(ProjectScope::Project(loaded.project_id()), agent, body)
            .await
            .map(|_| ())
    }
}

/// Maps an agent's role in the project onto its MCP toolset.
pub(super) const fn toolset_for(kind: AgentKind) -> McpToolset {
    match kind {
        AgentKind::Coordinator => McpToolset::Coordinator,
        AgentKind::Worker => McpToolset::Worker,
    }
}
