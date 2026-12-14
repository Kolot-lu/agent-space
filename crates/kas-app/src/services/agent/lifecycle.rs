//! Spawn, restart, send-input, pause/resume/stop and crash recovery.

use super::AgentService;
use crate::ports::{LaunchSpec, McpToolset, MessageDeliverer, PromptInput, ProviderAvailability};
use crate::{AppError, AppResult, provider_not_supported_yet};
use kas_domain::{
    Agent, AgentCommand, AgentEventKind, AgentId, AgentKind, AgentName, AgentStatus,
    AgentWorkspace, ModelChoice, PermissionMode, ProjectId, RoleName,
};

impl AgentService {
    /// Creates an agent, worktree and live session, ending in [`AgentStatus::Idle`].
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] for a missing project, [`AppError::Domain`] on bad
    /// transitions, [`AppError::Runtime`] when the project has no repo or worktree creation
    /// fails, or provider failures from the connector.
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
        let repo = project_entity
            .repos()
            .first()
            .ok_or_else(|| AppError::Runtime(format!("project `{project}` has no repositories")))?;
        let id = AgentId::from_uuid(self.deps.ids.next_uuid());
        let mut agent = Agent::new(id, project, name, role, kind, model, permission_mode);
        let worktree = self
            .deps
            .workspace
            .create_worktree(project, agent.name(), repo.path())
            .await?;
        agent.set_workspace(AgentWorkspace::Worktree {
            cwd: worktree.clone(),
            repo: repo.id(),
        });
        agent.apply(AgentCommand::Start)?;
        self.attach_live_session(&mut agent, worktree, None).await?;
        self.save_agent(agent).await
    }

    /// Restarts a previously [`AgentStatus::Stopped`] agent that still has a recorded session
    /// id and worktree, issuing fresh MCP credentials and asking the connector to resume into
    /// the existing provider session.
    ///
    /// Used by [`crate::services::CoordinatorService`] to bring a stopped project coordinator
    /// back without creating a new agent row.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the agent is missing, [`AppError::Runtime`] when it
    /// has no recorded session or worktree, [`AppError::Domain`] when it is not `Stopped`, or
    /// provider failures.
    pub async fn restart(&self, id: AgentId) -> AppResult<Agent> {
        let mut agent = self.load_agent(id).await?;
        let session_id = agent
            .session_id()
            .cloned()
            .ok_or_else(|| AppError::Runtime(format!("agent `{id}` has no session to resume")))?;
        let cwd = agent
            .workspace()
            .map(|workspace| workspace.cwd().to_path_buf())
            .ok_or_else(|| {
                AppError::Runtime(format!("agent `{id}` has no worktree to resume into"))
            })?;
        agent.apply(AgentCommand::Start)?;
        self.attach_live_session(&mut agent, cwd, Some(session_id))
            .await?;
        self.save_agent(agent).await
    }

    async fn attach_live_session(
        &self,
        agent: &mut Agent,
        cwd: std::path::PathBuf,
        resume_session: Option<kas_domain::SessionId>,
    ) -> AppResult<()> {
        let id = agent.id();
        let endpoint = self
            .deps
            .mcp
            .issue(id, agent.project_id(), toolset_for(agent.kind()))?;
        let sink = self.make_sink(id);
        let mut spec = LaunchSpec {
            agent_id: id,
            model: agent.model().clone(),
            permission_mode: agent.permission_mode(),
            cwd,
            resume_session,
            mcp: Some(endpoint),
            binary_override: None,
            extra_env: crate::ports::ProcessEnv::new(),
        };
        self.deps.launch.prepare(&mut spec).await?;
        let session = self.deps.connector.start(spec, sink).await?;
        agent.set_session(session.session_id());
        agent.apply(AgentCommand::SessionReady)?;
        self.insert_session(id, session);
        Ok(())
    }

    /// Loads an agent by id.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when missing, or storage failures.
    pub async fn get(&self, id: AgentId) -> AppResult<Agent> {
        self.load_agent(id).await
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
    pub async fn send_input(&self, id: AgentId, text: String) -> AppResult<()> {
        let mut agent = self.load_agent(id).await?;
        let session = self.require_session(id)?;
        if matches!(agent.status(), AgentStatus::Idle | AgentStatus::Starting) {
            agent.apply(AgentCommand::TurnStarted)?;
            self.save_agent(agent).await?;
        }
        session.prompt(PromptInput { text }).await
    }

    /// Cancels the live turn and moves Running/WaitingPermission → Pausing → Paused.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`], [`AppError::Domain`], or provider failures.
    pub async fn pause(&self, id: AgentId) -> AppResult<Agent> {
        let mut agent = self.load_agent(id).await?;
        let session = self.require_session(id)?;
        agent.apply(AgentCommand::Pause)?;
        agent = self.save_agent(agent).await?;
        session.cancel().await?;
        agent.apply(AgentCommand::PauseCompleted)?;
        self.save_agent(agent).await
    }

    /// Resumes a paused agent to [`AgentStatus::Running`] without prompting.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] or [`AppError::Domain`].
    pub async fn resume(&self, id: AgentId) -> AppResult<Agent> {
        let mut agent = self.load_agent(id).await?;
        agent.apply(AgentCommand::Resume)?;
        self.save_agent(agent).await
    }

    /// Closes the live session, stops the agent and removes it from the live map.
    ///
    /// Keeps `session_id` on the agent for a later resume.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`], [`AppError::Domain`], or provider/runtime failures.
    pub async fn stop(&self, id: AgentId) -> AppResult<Agent> {
        let mut agent = self.load_agent(id).await?;
        if let Some(session) = self.take_session(id) {
            session.close().await?;
        }
        self.deps.mcp.revoke(id)?;
        agent.apply(AgentCommand::Stop)?;
        self.save_agent(agent).await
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

    /// Loads all agents; for each in a live/in-flight status, applies [`AgentCommand::Stop`]
    /// (via [`Agent::apply`]), keeps `session_id` and worktree, saves, and publishes
    /// [`crate::AppEvent::AgentSaved`]. Returns the agents that were transitioned.
    ///
    /// Intended for a single call at daemon startup after a crash or reboot.
    ///
    /// # Errors
    /// Returns [`AppError::Domain`] if `Stop` is invalid for a recovered status, or storage
    /// failures while listing or saving.
    pub async fn recover_after_crash(&self) -> AppResult<Vec<Agent>> {
        let projects = self.deps.projects.list().await?;
        let mut recovered = Vec::new();
        for project in projects {
            let agents = self.deps.agents.list_by_project(project.id()).await?;
            for mut agent in agents {
                if !needs_crash_recovery(agent.status()) {
                    continue;
                }
                agent.apply(AgentCommand::Stop)?;
                let agent = self.save_agent(agent).await?;
                recovered.push(agent);
            }
        }
        Ok(recovered)
    }
}

#[async_trait::async_trait]
impl MessageDeliverer for AgentService {
    /// Delivers a mailbox digest as a new prompt to the agent's own live session.
    async fn deliver_inbox_prompt(&self, agent: AgentId, body: String) -> AppResult<()> {
        self.send_input(agent, body).await
    }
}

/// Maps an agent's role in the project onto its MCP toolset.
const fn toolset_for(kind: AgentKind) -> McpToolset {
    match kind {
        AgentKind::Coordinator => McpToolset::Coordinator,
        AgentKind::Worker => McpToolset::Worker,
    }
}

/// Statuses that cannot survive a daemon restart (no live process/session).
fn needs_crash_recovery(status: &AgentStatus) -> bool {
    matches!(
        status,
        AgentStatus::Starting
            | AgentStatus::Running
            | AgentStatus::Pausing
            | AgentStatus::WaitingPermission
            | AgentStatus::WaitingLimit { .. }
    )
}
