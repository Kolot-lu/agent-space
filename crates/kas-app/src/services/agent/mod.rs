//! Agent lifecycle, live sessions and permission policy.

mod activity;
mod chunk_burst;
mod delivery;
mod drain;
mod env_guard;
mod exec_env;
mod launch;
mod lifecycle;
mod limit_resume;
mod liveness;
mod model_switch;
mod pause;
mod permissions;
mod prompt_queue;
mod queue;
mod read_guard;
mod recent_events;
mod recover;
mod remove;
mod repos_line;
mod send_user;
mod sleep;
mod slots;
mod spawn;
mod spawn_workspace;
mod state_note;
mod steer;
mod storage;
mod task_start;
mod tooling_launch;
mod turn_time;
mod update;
mod user_message;
mod waiting_reply;
mod wake;
mod working_copy;
mod workspace_ops;
mod workspace_pick;

pub use drain::{UPDATE_RESUME_PROMPT, UpdateResume, is_busy_status};
pub use remove::{AgentRemoval, UnsavedCheckout};
pub use workspace_ops::{ReleasedCheckout, RepoSyncOutcome};

use crate::ports::{AgentSession, EventSink, MessageDeliverer};
use crate::{AppError, AppEvent, AppResult, Deps, MailboxService, ProjectScope};
use kas_domain::{Agent, AgentEvent, AgentEventKind, AgentId, ProjectId};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock, Weak};

pub use activity::{ActivityCommand, ActivityTask, ActivityToolCall, AgentActivity};

pub(super) use crate::services::lock;

/// What [`AgentService::pause_all`] did.
#[derive(Debug, Clone)]
pub struct PauseAll {
    /// Agents successfully moved to [`kas_domain::AgentStatus::Paused`].
    pub paused: Vec<Agent>,
    /// Per-agent failures (`name: pause failed: …`).
    pub failures: Vec<(AgentId, String)>,
}

/// Spawns and drives agents: live sessions, status transitions and permission policy.
pub struct AgentService {
    deps: Deps,
    mailbox: Arc<MailboxService>,
    sessions: Arc<Mutex<HashMap<AgentId, Arc<dyn AgentSession>>>>,
    storage: Mutex<Option<Arc<crate::services::StorageService>>>,
    reports: Mutex<Option<Arc<crate::services::ReportService>>>,
    tooling: Mutex<Option<Arc<crate::services::ToolingService>>>,
    usage: Mutex<Option<Arc<crate::services::UsageService>>>,
    context: Arc<Mutex<Option<Arc<crate::services::ContextService>>>>,
    redaction: Mutex<Option<Arc<crate::services::secrets::SecretRedaction>>>,
    spawn_warnings: Mutex<HashMap<AgentId, String>>,
    first_prompts: Mutex<HashSet<AgentId>>,
    drain: Mutex<Option<Vec<AgentId>>>,
    liveness: Arc<liveness::Liveness>,
    bursts: Mutex<HashMap<AgentId, Arc<chunk_burst::ChunkBurst>>>,
    slots: Mutex<slots::Slots>,
    preview: Mutex<Option<Weak<crate::services::PreviewService>>>,
    commands: Mutex<Option<Weak<crate::services::CommandService>>>,
    questions: Arc<Mutex<Option<Weak<crate::services::QuestionService>>>>,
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
            storage: Mutex::new(None),
            reports: Mutex::new(None),
            tooling: Mutex::new(None),
            usage: Mutex::new(None),
            context: Arc::new(Mutex::new(None)),
            redaction: Mutex::new(None),
            spawn_warnings: Mutex::new(HashMap::new()),
            first_prompts: Mutex::new(HashSet::new()),
            drain: Mutex::new(None),
            liveness: Arc::new(liveness::Liveness::default()),
            bursts: Mutex::new(HashMap::new()),
            slots: Mutex::new(slots::Slots::default()),
            preview: Mutex::new(None),
            commands: Mutex::new(None),
            questions: Arc::new(Mutex::new(None)),
        }
    }

    /// Binds the project redactor applied to text attachments.
    pub fn bind_redaction(&self, redaction: Arc<crate::services::secrets::SecretRedaction>) {
        *lock(&self.redaction) = Some(redaction);
    }

    pub(crate) fn redaction(&self) -> Option<Arc<crate::services::secrets::SecretRedaction>> {
        lock(&self.redaction).clone()
    }

    /// Binds the usage ledger used after billed turns and before spawn.
    pub fn bind_usage(&self, usage: Arc<crate::services::UsageService>) {
        *lock(&self.usage) = Some(usage);
    }

    pub(crate) fn usage(&self) -> Option<Arc<crate::services::UsageService>> {
        lock(&self.usage).clone()
    }

    /// Binds project MCP servers resolved at agent launch.
    ///
    /// [`crate::ports::LaunchPrep`] cannot look up the agent: the row is saved after
    /// [`crate::ports::LaunchPrep::prepare`], and [`crate::ports::LaunchSpec`] has no role.
    pub fn bind_tooling(&self, tooling: Arc<crate::services::ToolingService>) {
        *lock(&self.tooling) = Some(tooling);
    }

    pub(crate) fn tooling(&self) -> Option<Arc<crate::services::ToolingService>> {
        lock(&self.tooling).clone()
    }

    /// Binds the project storage service used for zone roots and temp redirection.
    pub fn bind_storage(&self, storage: Arc<crate::services::StorageService>) {
        *lock(&self.storage) = Some(storage);
    }

    pub(crate) fn storage(&self) -> Option<Arc<crate::services::StorageService>> {
        lock(&self.storage).clone()
    }

    /// Binds the report service used when an agent fails or its process exits.
    pub fn bind_reports(&self, reports: Arc<crate::services::ReportService>) {
        *lock(&self.reports) = Some(reports);
    }

    pub(crate) fn reports(&self) -> Option<Arc<crate::services::ReportService>> {
        lock(&self.reports).clone()
    }

    /// The streamed text of `agent` that may still wait to be sent. One per agent, shared by
    /// every session it has, so any append to its timeline can send that text first.
    fn burst(&self, agent: AgentId) -> Arc<chunk_burst::ChunkBurst> {
        Arc::clone(
            lock(&self.bursts)
                .entry(agent)
                .or_insert_with(|| chunk_burst::ChunkBurst::new(agent, self.deps.clone())),
        )
    }

    /// Appends one event to the timeline of `agent` and publishes it: streamed text that waits
    /// is sent first, so a chunk can never land after an event that came later. Every append
    /// to an agent's timeline outside the event sink goes through here.
    pub(super) async fn record_event(
        &self,
        agent: AgentId,
        kind: AgentEventKind,
    ) -> AppResult<AgentEvent> {
        let waiting = lock(&self.bursts).get(&agent).cloned();
        if let Some(burst) = waiting {
            burst.flush().await;
        }
        let at = self.deps.clock.now();
        let event = self.deps.event_log.append(agent, at, kind).await?;
        self.deps.bus.publish(AppEvent::AgentEventAppended {
            event: event.clone(),
        });
        Ok(event)
    }

    fn make_sink(&self, agent_id: AgentId) -> Arc<dyn EventSink> {
        Arc::new(delivery::AgentEventSink {
            agent_id,
            deps: self.deps.clone(),
            mailbox: Arc::clone(&self.mailbox),
            sessions: Arc::downgrade(&self.sessions),
            reports: self.reports(),
            usage: self.usage(),
            context: Arc::clone(&self.context),
            questions: Arc::clone(&self.questions),
            liveness: Arc::clone(&self.liveness),
            turn: turn_time::TurnClock::new(),
            chunks: self.burst(agent_id),
        })
    }

    fn insert_session(&self, id: AgentId, session: Arc<dyn AgentSession>) {
        if let Ok(mut map) = self.sessions.lock() {
            map.insert(id, session);
        }
    }

    fn take_session(&self, id: AgentId) -> Option<Arc<dyn AgentSession>> {
        // A session that is gone ends no more turns.
        self.liveness.cancelled_turn_ended(id);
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

    /// Ids currently present in the live session map.
    fn live_session_ids(&self) -> Vec<AgentId> {
        self.sessions
            .lock()
            .map_or_default(|map| map.keys().copied().collect())
    }

    /// Process ids of the live provider sessions that have one.
    pub(crate) fn session_pids(&self) -> HashMap<AgentId, u32> {
        self.sessions.lock().map_or_default(|map| {
            map.iter()
                .filter_map(|(id, session)| session.process_id().map(|pid| (*id, pid)))
                .collect()
        })
    }

    async fn load_project(&self, id: ProjectId) -> AppResult<kas_domain::Project> {
        crate::services::lookup::load_project(&self.deps, id).await
    }

    async fn load_agent(&self, id: AgentId) -> AppResult<Agent> {
        load_agent(&self.deps, id).await
    }

    /// An agent to act on: in `scope` and not removed.
    async fn load_scoped_agent(&self, scope: ProjectScope, id: AgentId) -> AppResult<Agent> {
        present(scope.check(self.load_agent(id).await?)?)
    }

    async fn load_present_agent(&self, id: AgentId) -> AppResult<Agent> {
        present(self.load_agent(id).await?)
    }

    async fn save_agent(&self, agent: Agent) -> AppResult<Agent> {
        let saved = save_agent(&self.deps, agent).await?;
        self.liveness.observe(&saved, self.deps.clock.now());
        Ok(saved)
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

    async fn deliver_queued_prompts(&self, agent: AgentId) -> AppResult<bool> {
        match self.target.get().and_then(Weak::upgrade) {
            Some(service) => service.deliver_queued_prompts(agent).await,
            None => Ok(false),
        }
    }
}

fn session_from_map(
    sessions: &Mutex<HashMap<AgentId, Arc<dyn AgentSession>>>,
    id: AgentId,
) -> Option<Arc<dyn AgentSession>> {
    sessions.lock().ok().and_then(|map| map.get(&id).cloned())
}

async fn load_agent(deps: &Deps, id: AgentId) -> AppResult<Agent> {
    crate::services::lookup::not_found("agent", id.to_string(), deps.agents.get(id).await?)
}

/// A removed agent is history: it can be read but takes no command, prompt or mail.
fn present(agent: Agent) -> AppResult<Agent> {
    if agent.is_removed() {
        return Err(AppError::Validation(format!(
            "agent `{}` was removed",
            agent.name().as_str()
        )));
    }
    Ok(agent)
}

/// Stores a whole agent: for a new one. Changes of a stored agent go through
/// [`update::update_agent`].
async fn save_agent(deps: &Deps, agent: Agent) -> AppResult<Agent> {
    deps.agents.save(&agent).await?;
    deps.bus.publish(AppEvent::AgentSaved {
        agent: agent.clone(),
    });
    Ok(agent)
}
