//! Agent lifecycle, live sessions and permission policy.

use crate::ports::{
    AgentSession, EventSink, LaunchSpec, MessageDeliverer, PermissionPrompt, PromptInput,
};
use crate::{AppError, AppEvent, AppResult, Deps, MailboxService};
use as_domain::{
    Agent, AgentCommand, AgentEventKind, AgentId, AgentKind, AgentName, AgentStatus, Answerer,
    ModelChoice, PermissionMode, PermissionOptionKind, PermissionRequest, PermissionRequestId,
    ProjectId, RoleName,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, Weak};

/// Spawns and drives agents: live sessions, status transitions and permission policy.
pub struct AgentService {
    deps: Deps,
    mailbox: Arc<MailboxService>,
    sessions: Arc<Mutex<HashMap<AgentId, Arc<dyn AgentSession>>>>,
}

impl AgentService {
    /// Builds a service over shared deps and the mailbox used for `TurnFinished` delivery.
    ///
    /// `mailbox` is normally the same `Arc` shared with the UI and MCP surfaces; see
    /// [`build_agent_graph`] to wire a mailbox that delivers into this service's own sessions.
    #[must_use]
    pub fn new(deps: Deps, mailbox: Arc<MailboxService>) -> Self {
        Self {
            deps,
            mailbox,
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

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
        agent.set_worktree(worktree.clone());
        agent.apply(AgentCommand::Start)?;
        let sink = self.make_sink(id);
        let spec = LaunchSpec {
            agent_id: id,
            model: agent.model().clone(),
            permission_mode: agent.permission_mode(),
            cwd: worktree,
            resume_session: None,
            mcp: None,
        };
        let session = self.deps.connector.start(spec, sink).await?;
        agent.set_session(session.session_id());
        agent.apply(AgentCommand::SessionReady)?;
        self.insert_session(id, session);
        self.save_agent(agent).await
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

    /// Answers a pending permission request and notifies the live session.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`], [`AppError::Domain`], or provider failures.
    pub async fn answer_permission(
        &self,
        request: PermissionRequestId,
        option_id: String,
        by: Answerer,
    ) -> AppResult<PermissionRequest> {
        resolve_permission(&self.deps, &self.sessions, request, option_id, by).await
    }

    /// Loads all agents; for each in a live/in-flight status, applies [`AgentCommand::Stop`]
    /// (via [`Agent::apply`]), keeps `session_id` and worktree, saves, and publishes
    /// [`AppEvent::AgentSaved`]. Returns the agents that were transitioned.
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

    fn make_sink(&self, agent_id: AgentId) -> Arc<dyn EventSink> {
        Arc::new(AgentEventSink {
            agent_id,
            deps: self.deps.clone(),
            mailbox: Arc::clone(&self.mailbox),
            sessions: Arc::clone(&self.sessions),
        })
    }

    fn insert_session(&self, id: AgentId, session: Arc<dyn AgentSession>) {
        if let Ok(mut map) = self.sessions.lock() {
            map.insert(id, session);
        }
    }

    fn take_session(&self, id: AgentId) -> Option<Arc<dyn AgentSession>> {
        self.sessions
            .lock()
            .ok()
            .and_then(|mut map| map.remove(&id))
    }

    fn require_session(&self, id: AgentId) -> AppResult<Arc<dyn AgentSession>> {
        session_from_map(&self.sessions, id).ok_or_else(|| AppError::NotFound {
            entity: "agent_session",
            id: id.to_string(),
        })
    }

    async fn load_project(&self, id: ProjectId) -> AppResult<as_domain::Project> {
        self.deps
            .projects
            .get(id)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "project",
                id: id.to_string(),
            })
    }

    async fn load_agent(&self, id: AgentId) -> AppResult<Agent> {
        load_agent(&self.deps, id).await
    }

    async fn save_agent(&self, agent: Agent) -> AppResult<Agent> {
        save_agent(&self.deps, agent).await
    }
}

#[async_trait::async_trait]
impl MessageDeliverer for AgentService {
    /// Delivers a mailbox digest as a new prompt to the agent's own live session.
    async fn deliver_inbox_prompt(&self, agent: AgentId, body: String) -> AppResult<()> {
        self.send_input(agent, body).await
    }
}

/// Builds one [`AgentService`] and its [`MailboxService`], wired so mailbox deliveries reach
/// the agent's own live session.
///
/// `MailboxService` needs a deliverer at construction; the deliverer that actually reaches live
/// sessions is `AgentService` itself, which in turn owns the mailbox. This breaks that cycle with
/// a `Weak`-backed late binding set right after both are built, instead of `unsafe` or a global.
/// Share both returned `Arc`s with every surface (UI, MCP) that must see the same live sessions
/// and inbox state.
#[must_use]
pub fn build_agent_graph(deps: Deps) -> (Arc<AgentService>, Arc<MailboxService>) {
    let late_deliverer = Arc::new(LateBoundAgentDeliverer::new());
    let mailbox = Arc::new(MailboxService::new(
        deps.clone(),
        Arc::clone(&late_deliverer) as Arc<dyn MessageDeliverer>,
    ));
    let agents = Arc::new(AgentService::new(deps, Arc::clone(&mailbox)));
    late_deliverer.bind(&agents);
    (agents, mailbox)
}

/// `MessageDeliverer` that forwards to an [`AgentService`] bound after both are constructed.
struct LateBoundAgentDeliverer {
    target: OnceLock<Weak<AgentService>>,
}

impl LateBoundAgentDeliverer {
    fn new() -> Self {
        Self {
            target: OnceLock::new(),
        }
    }

    /// Binds the live service. Call once, immediately after both are constructed.
    fn bind(&self, agents: &Arc<AgentService>) {
        let _ = self.target.set(Arc::downgrade(agents));
    }
}

#[async_trait::async_trait]
impl MessageDeliverer for LateBoundAgentDeliverer {
    async fn deliver_inbox_prompt(&self, agent: AgentId, body: String) -> AppResult<()> {
        match self.target.get().and_then(Weak::upgrade) {
            Some(service) => service.deliver_inbox_prompt(agent, body).await,
            // Not yet bound (should not happen past `build_agent_graph`) or the service was
            // dropped; nothing live to deliver into.
            None => Ok(()),
        }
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

fn session_from_map(
    sessions: &Mutex<HashMap<AgentId, Arc<dyn AgentSession>>>,
    id: AgentId,
) -> Option<Arc<dyn AgentSession>> {
    sessions.lock().ok().and_then(|map| map.get(&id).cloned())
}

async fn load_agent(deps: &Deps, id: AgentId) -> AppResult<Agent> {
    deps.agents
        .get(id)
        .await?
        .ok_or_else(|| AppError::NotFound {
            entity: "agent",
            id: id.to_string(),
        })
}

async fn save_agent(deps: &Deps, agent: Agent) -> AppResult<Agent> {
    deps.agents.save(&agent).await?;
    deps.bus.publish(AppEvent::AgentSaved {
        agent: agent.clone(),
    });
    Ok(agent)
}

async fn apply_command(deps: &Deps, id: AgentId, command: AgentCommand) -> AppResult<Agent> {
    let mut agent = load_agent(deps, id).await?;
    agent.apply(command)?;
    save_agent(deps, agent).await
}

async fn resolve_permission(
    deps: &Deps,
    sessions: &Mutex<HashMap<AgentId, Arc<dyn AgentSession>>>,
    request_id: PermissionRequestId,
    option_id: String,
    by: Answerer,
) -> AppResult<PermissionRequest> {
    let mut request =
        deps.permissions
            .get(request_id)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "permission_request",
                id: request_id.to_string(),
            })?;
    request.answer(&option_id, by)?;
    deps.permissions.save(&request).await?;
    deps.bus.publish(AppEvent::PermissionSaved {
        request: request.clone(),
    });
    let agent_id = request.agent_id();
    if let Some(session) = session_from_map(sessions, agent_id) {
        session.answer_permission(request_id, &option_id).await?;
    }
    let mut agent = load_agent(deps, agent_id).await?;
    if matches!(agent.status(), AgentStatus::WaitingPermission) {
        agent.apply(AgentCommand::PermissionResolved)?;
        save_agent(deps, agent).await?;
    }
    Ok(request)
}

struct AgentEventSink {
    agent_id: AgentId,
    deps: Deps,
    mailbox: Arc<MailboxService>,
    sessions: Arc<Mutex<HashMap<AgentId, Arc<dyn AgentSession>>>>,
}

#[async_trait::async_trait]
impl EventSink for AgentEventSink {
    async fn emit(&self, kind: AgentEventKind) {
        let at = self.deps.clock.now();
        let Ok(event) = self
            .deps
            .event_log
            .append(self.agent_id, at, kind.clone())
            .await
        else {
            return;
        };
        self.deps
            .bus
            .publish(AppEvent::AgentEventAppended { event });
        match kind {
            AgentEventKind::TurnFinished { .. } => {
                let _ = apply_command(&self.deps, self.agent_id, AgentCommand::TurnFinished).await;
                // Detached: delivery may itself prompt this agent's session, which is this
                // live-session task's own caller for `TurnFinished` — awaiting it inline here
                // would self-deadlock-guard against that re-entrant prompt. Errors are logged,
                // not fatal, and never block the event stream.
                let mailbox = Arc::clone(&self.mailbox);
                let agent_id = self.agent_id;
                tokio::spawn(async move {
                    if let Err(err) = mailbox.on_turn_finished(agent_id).await {
                        tracing::warn!(%agent_id, %err, "mailbox delivery after turn finished failed");
                    }
                });
            }
            AgentEventKind::PermissionRequested { .. } => {
                let _ = apply_command(&self.deps, self.agent_id, AgentCommand::PermissionRequested)
                    .await;
            }
            AgentEventKind::Error { message } => {
                let _ = apply_command(
                    &self.deps,
                    self.agent_id,
                    AgentCommand::Fail { reason: message },
                )
                .await;
            }
            AgentEventKind::Exited { exit_code } => {
                let reason = match exit_code {
                    Some(code) => format!("process exited with code {code}"),
                    None => "process exited".to_owned(),
                };
                let _ =
                    apply_command(&self.deps, self.agent_id, AgentCommand::Fail { reason }).await;
            }
            _ => {}
        }
    }

    async fn request_permission(&self, prompt: PermissionPrompt) -> PermissionRequestId {
        match self.request_permission_inner(prompt).await {
            Ok(id) => id,
            Err(_) => PermissionRequestId::from_uuid(self.deps.ids.next_uuid()),
        }
    }
}

impl AgentEventSink {
    async fn request_permission_inner(
        &self,
        prompt: PermissionPrompt,
    ) -> AppResult<PermissionRequestId> {
        let id = PermissionRequestId::from_uuid(self.deps.ids.next_uuid());
        let request = PermissionRequest::new(
            id,
            self.agent_id,
            prompt.tool_title.clone(),
            prompt.description.clone(),
            prompt.options.clone(),
            self.deps.clock.now(),
        )?;
        self.deps.permissions.save(&request).await?;
        self.deps.bus.publish(AppEvent::PermissionSaved {
            request: request.clone(),
        });
        let at = self.deps.clock.now();
        if let Ok(event) = self
            .deps
            .event_log
            .append(
                self.agent_id,
                at,
                AgentEventKind::PermissionRequested { request_id: id },
            )
            .await
        {
            self.deps
                .bus
                .publish(AppEvent::AgentEventAppended { event });
        }
        apply_command(&self.deps, self.agent_id, AgentCommand::PermissionRequested).await?;
        let mode = load_agent(&self.deps, self.agent_id)
            .await?
            .permission_mode();
        if let Some(option_id) = policy_auto_option(mode, &prompt) {
            resolve_permission(&self.deps, &self.sessions, id, option_id, Answerer::Policy).await?;
        }
        Ok(id)
    }
}

fn policy_auto_option(mode: PermissionMode, prompt: &PermissionPrompt) -> Option<String> {
    let allow = first_allow_option(prompt)?;
    match mode {
        PermissionMode::Manual => None,
        PermissionMode::Auto => Some(allow),
        PermissionMode::AcceptEdits => {
            if looks_like_edit(prompt) {
                Some(allow)
            } else {
                None
            }
        }
    }
}

fn first_allow_option(prompt: &PermissionPrompt) -> Option<String> {
    prompt.options.iter().find_map(|option| {
        matches!(
            option.kind,
            PermissionOptionKind::AllowOnce | PermissionOptionKind::AllowAlways
        )
        .then(|| option.id.clone())
    })
}

const EDIT_MARKERS: [&str; 3] = ["edit", "write", "apply_patch"];

fn looks_like_edit(prompt: &PermissionPrompt) -> bool {
    let title = prompt.tool_title.to_ascii_lowercase();
    let description = prompt.description.to_ascii_lowercase();
    EDIT_MARKERS
        .iter()
        .any(|marker| title.contains(marker) || description.contains(marker))
}
