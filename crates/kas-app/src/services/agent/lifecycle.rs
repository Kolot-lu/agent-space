//! Spawn, restart, send-input, stop and crash recovery.

use super::AgentService;
use crate::ports::{LaunchSpec, McpToolset, MessageDeliverer, PromptInput, ProviderAvailability};
use crate::{AppError, AppResult, ProjectScope, provider_not_supported_yet};
use kas_domain::{
    Agent, AgentCommand, AgentEventKind, AgentId, AgentKind, AgentName, AgentStatus,
    AgentWorkspace, IsolationMode, ModelChoice, PermissionMode, Project, ProjectId, RoleName,
};
use std::path::PathBuf;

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
        let (workspace, cwd) = self
            .resolve_spawn_workspace(&project_entity, agent.name())
            .await?;
        agent.set_workspace(workspace);
        agent.apply(AgentCommand::Start)?;
        self.attach_live_session(&mut agent, cwd, None).await?;
        self.save_agent(agent).await
    }

    /// Restarts a previously [`AgentStatus::Stopped`] agent that still has a recorded session
    /// id and working directory, issuing fresh MCP credentials and asking the connector to
    /// resume into the existing provider session.
    ///
    /// Used by [`crate::services::CoordinatorService`] to bring a stopped project coordinator
    /// back without creating a new agent row.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the agent is missing, [`AppError::Runtime`] when it
    /// has no recorded session or working directory, [`AppError::Domain`] when it is not
    /// `Stopped`, or provider failures.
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
                AppError::Runtime(format!(
                    "agent `{id}` has no working directory to resume into"
                ))
            })?;
        agent.apply(AgentCommand::Start)?;
        self.attach_live_session(&mut agent, cwd, Some(session_id))
            .await?;
        self.save_agent(agent).await
    }

    async fn resolve_spawn_workspace(
        &self,
        project: &Project,
        agent_name: &AgentName,
    ) -> AppResult<(AgentWorkspace, PathBuf)> {
        match project.isolation() {
            IsolationMode::InPlace => {
                let cwd = project.root().to_path_buf();
                Ok((AgentWorkspace::InPlace { cwd: cwd.clone() }, cwd))
            }
            IsolationMode::Worktrees => {
                let scan = self.deps.folder_scanner.scan(project.root()).await?;
                let has = |repo: &kas_domain::Repo| {
                    scan.repos.iter().any(|detected| {
                        detected.path.as_path() == repo.path() && detected.has_commits
                    })
                };
                let repo = project
                    .primary_repo()
                    .filter(|repo| has(repo))
                    .or_else(|| project.repos().iter().find(|repo| has(repo)))
                    .ok_or_else(|| AppError::Validation("repository has no commits yet".into()))?;
                self.refuse_if_disk_paused(project)?;
                let zone = self.zone_for(project).await?;
                let cwd = self
                    .deps
                    .workspace
                    .create_worktree(&zone, agent_name, repo.path())
                    .await?;
                Ok((
                    AgentWorkspace::Worktree {
                        cwd: cwd.clone(),
                        repo: repo.id(),
                    },
                    cwd,
                ))
            }
        }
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
            extra_mcp: Vec::new(),
        };
        self.deps.launch.prepare(&mut spec).await?;
        super::exec_env::add_exec_env(&mut spec, self.deps.kas_bin.as_deref());
        self.fill_extra_mcp(&mut spec, agent).await?;
        self.deliver_launch_skills(&spec, agent).await;
        self.redirect_temp(&mut spec, agent).await?;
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
    ) -> AppResult<()> {
        self.load_scoped_agent(scope, id).await?;
        self.prompt_session(id, PromptInput::text(text)).await
    }

    pub(super) async fn prompt_session(&self, id: AgentId, input: PromptInput) -> AppResult<()> {
        let mut agent = self.load_agent(id).await?;
        let session = self.require_session(id)?;
        if matches!(agent.status(), AgentStatus::Idle | AgentStatus::Starting) {
            agent.apply(AgentCommand::TurnStarted)?;
            self.save_agent(agent).await?;
        }
        session.prompt(input).await
    }

    /// Closes the live session, stops the agent and removes it from the live map.
    ///
    /// Keeps `session_id` on the agent for a later resume.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`], [`AppError::Domain`], or provider/runtime failures.
    pub async fn stop(&self, scope: ProjectScope, id: AgentId) -> AppResult<Agent> {
        let mut agent = self.load_scoped_agent(scope, id).await?;
        if let Some(session) = self.take_session(id) {
            session.close().await?;
        }
        self.deps.mcp.revoke(id)?;
        agent.apply(AgentCommand::Stop)?;
        let saved = self.save_agent(agent).await?;
        if let Some(storage) = self.storage() {
            storage.schedule_scan(saved.project_id());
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
        let loaded = self.load_agent(agent).await?;
        self.send_input(ProjectScope::Project(loaded.project_id()), agent, body)
            .await
    }
}

/// Maps an agent's role in the project onto its MCP toolset.
const fn toolset_for(kind: AgentKind) -> McpToolset {
    match kind {
        AgentKind::Coordinator => McpToolset::Coordinator,
        AgentKind::Worker => McpToolset::Worker,
    }
}

fn needs_crash_recovery(status: &AgentStatus) -> bool {
    matches!(
        status,
        AgentStatus::Starting
            | AgentStatus::Running
            | AgentStatus::Pausing
            | AgentStatus::WaitingPermission
    )
}
