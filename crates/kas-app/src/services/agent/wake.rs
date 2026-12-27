//! Start sessions under the live-session cap: admission, eviction and waking asleep agents.

use super::AgentService;
use super::slots::Queued;
use crate::ports::{PromptInput, QueuedKind};
use crate::{AppError, AppResult};
use kas_domain::{
    Agent, AgentCommand, AgentEventKind, AgentId, AgentKind, AgentStatus, SleepReason,
};
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;

/// An idle worker must have been idle this long before a queued start may evict it.
const EVICT_MIN_IDLE: time::Duration = time::Duration::seconds(60);

/// Line put before the state block when a fresh session replaces a closed one.
const FRESH_SESSION_LINE: &str =
    "Your previous session was closed to free memory; here is where you were.";

/// Outcome of asking for a slot.
pub(super) enum Admission {
    /// A slot is reserved for the agent; release it once the start finished.
    Admitted,
    /// The agent waits in the start queue at this 1-based position.
    Queued(u32),
}

/// A session that was just started for a queued or asleep agent.
pub(super) struct Started {
    pub(super) agent: Agent,
    /// A new provider session replaced a closed one (the old history is gone).
    pub(super) fresh: bool,
}

impl AgentService {
    /// Reserves a slot for `agent`, evicting the longest-idle worker when the cap is full.
    /// Coordinators always get one. Without room: queues when `may_queue`, else starts over
    /// the cap (restart paths prompt right after and cannot wait).
    pub(super) async fn admit(
        &self,
        agent: &Agent,
        kind: QueuedKind,
        user: bool,
        prompt: Option<PromptInput>,
        may_queue: bool,
    ) -> AppResult<Admission> {
        let id = agent.id();
        if super::lock(&self.slots).is_queued(id) {
            return Ok(Admission::Queued(self.enqueue(agent, kind, user, prompt)));
        }
        if agent.kind() == AgentKind::Coordinator {
            super::lock(&self.slots).reserve(id);
            return Ok(Admission::Admitted);
        }
        if self.try_reserve(id) || (self.evict_one(id).await? && self.try_reserve(id)) {
            return Ok(Admission::Admitted);
        }
        if !may_queue {
            super::lock(&self.slots).reserve(id);
            return Ok(Admission::Admitted);
        }
        Ok(Admission::Queued(self.enqueue(agent, kind, user, prompt)))
    }

    pub(super) fn enqueue(
        &self,
        agent: &Agent,
        kind: QueuedKind,
        user: bool,
        prompt: Option<PromptInput>,
    ) -> u32 {
        let position = super::lock(&self.slots).enqueue(Queued {
            agent: agent.id(),
            project: agent.project_id(),
            kind,
            since: self.deps.clock.now(),
            user,
            prompt,
        });
        self.publish_slots();
        position
    }

    /// Reserves a slot when the cap leaves room.
    pub(super) fn try_reserve(&self, id: AgentId) -> bool {
        let sessions = self.live_process_count();
        let mut slots = super::lock(&self.slots);
        if !slots.has_room(sessions) {
            return false;
        }
        slots.reserve(id);
        true
    }

    /// Sessions whose provider process is alive.
    pub(super) fn live_process_count(&self) -> u32 {
        let count = self.sessions.lock().map_or(0, |map| {
            map.values()
                .filter(|session| session.process_id().is_some())
                .count()
        });
        u32::try_from(count).unwrap_or(u32::MAX)
    }

    /// Puts the longest-idle evictable worker to sleep (idle ≥ 60 s, live session, no preview
    /// server, session lock free). Returns whether one was closed.
    pub(super) async fn evict_one(&self, except: AgentId) -> AppResult<bool> {
        let now = self.deps.clock.now();
        let mut idle = self.liveness.idle_since();
        idle.sort_by_key(|(_, since)| *since);
        for (id, since) in idle {
            if id == except
                || now - since < EVICT_MIN_IDLE
                || super::session_from_map(&self.sessions, id).is_none()
                || self.kept_awake(id)
            {
                continue;
            }
            match self.load_agent(id).await {
                Ok(agent) if agent.kind() == AgentKind::Worker => {}
                Ok(_) | Err(AppError::NotFound { .. }) => continue,
                Err(err) => return Err(err),
            }
            let gate = self.liveness.session_lock(id);
            let Ok(_held) = gate.try_lock() else {
                continue;
            };
            if self.close_idle_locked(id, SleepReason::SlotNeeded).await? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Starts the session of an asleep or queued (`Created`) agent that holds a reserved
    /// slot; the caller holds its session lock. Always releases the slot. On failure the agent
    /// is stopped (session id kept) and the coordinator hears about it.
    pub(super) async fn start_admitted(&self, agent: Agent) -> AppResult<Started> {
        let id = agent.id();
        let woke = matches!(agent.status(), AgentStatus::Asleep);
        let result = self.start_session(agent).await;
        super::lock(&self.slots).release(id);
        self.publish_slots();
        match result {
            Ok(started) => {
                if woke {
                    let fresh = started.fresh;
                    self.append_event(id, AgentEventKind::SessionResumed { fresh })
                        .await;
                }
                Ok(started)
            }
            Err(err) => {
                self.fail_start(id, format!("could not wake: {err}")).await;
                Err(err)
            }
        }
    }

    async fn start_session(&self, mut agent: Agent) -> AppResult<Started> {
        let cwd = agent_cwd(&agent)?;
        let woke = matches!(agent.status(), AgentStatus::Asleep);
        let previous = agent.session_id().cloned().filter(|_| woke);
        agent.apply(AgentCommand::Start)?;
        let fresh = self.attach_resuming(&mut agent, cwd, previous).await? && woke;
        let agent = self.save_agent(agent).await?;
        Ok(Started { agent, fresh })
    }

    /// Attaches a session that reloads `previous` when the provider can, else (or when the
    /// reload fails with a provider error) a fresh one. Returns whether it is fresh.
    pub(super) async fn attach_resuming(
        &self,
        agent: &mut Agent,
        cwd: PathBuf,
        previous: Option<kas_domain::SessionId>,
    ) -> AppResult<bool> {
        let resume =
            previous.filter(|_| self.deps.connector.supports_resume(&agent.model().provider));
        let fresh = if let Some(session) = resume {
            match self
                .attach_live_session(agent, cwd.clone(), Some(session))
                .await
            {
                Ok(()) => false,
                Err(AppError::Provider(reason)) => {
                    tracing::info!(agent_id = %agent.id(), %reason, "reload failed; fresh session");
                    self.attach_live_session(agent, cwd, None).await?;
                    true
                }
                Err(err) => return Err(err),
            }
        } else {
            self.attach_live_session(agent, cwd, None).await?;
            true
        };
        if fresh {
            super::lock(&self.first_prompts).remove(&agent.id());
        }
        Ok(fresh)
    }

    /// Stops an agent whose session could not start and reports it. Boxed with a declared type:
    /// the report can prompt a reviewer, which can start a session again.
    fn fail_start(
        &self,
        id: AgentId,
        reason: String,
    ) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            let _ = self.take_session(id);
            if let Err(revoke) = self.deps.mcp.revoke(id) {
                tracing::warn!(agent_id = %id, %revoke, "revoke after a failed start failed");
            }
            let stopped = match self.load_agent(id).await {
                Ok(mut agent) => {
                    agent.apply(AgentCommand::Stop).is_ok() && self.save_agent(agent).await.is_ok()
                }
                Err(_) => false,
            };
            if stopped
                && let Some(reports) = self.reports()
                && let Err(report_err) = reports.agent_failed(id, reason, false).await
            {
                tracing::warn!(agent_id = %id, %report_err, "wake failure report failed");
            }
        })
    }

    /// Puts the state block in front of the first prompt of a fresh session.
    pub(super) async fn with_fresh_context(&self, id: AgentId, input: PromptInput) -> PromptInput {
        let block = match self.context() {
            Some(context) => context.state_block(id).await.unwrap_or_else(|err| {
                tracing::warn!(agent_id = %id, %err, "state block for a fresh session failed");
                String::new()
            }),
            None => String::new(),
        };
        let mut input = input;
        input.text = if block.is_empty() {
            format!("{FRESH_SESSION_LINE}\n\n{}", input.text)
        } else {
            format!("{FRESH_SESSION_LINE}\n\n{block}\n\n{}", input.text)
        };
        input
    }

    /// Whether a preview server runs in the agent's workspace (never slept automatically).
    pub(crate) fn kept_awake(&self, id: AgentId) -> bool {
        super::lock(&self.preview)
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
            .is_some_and(|preview| preview.serving_agents().contains(&id))
    }
}

/// Whether a prompt must start a session first.
pub(super) fn needs_start(status: &AgentStatus) -> bool {
    matches!(status, AgentStatus::Asleep | AgentStatus::Created)
}

/// Folder to start the agent's session in. An idle folder removed with the stopped agent or
/// by the user is made again.
pub(super) fn agent_cwd(agent: &Agent) -> AppResult<PathBuf> {
    let workspace = agent.workspace().ok_or_else(|| {
        AppError::Runtime(format!(
            "agent `{}` has no working directory to start in",
            agent.id()
        ))
    })?;
    if let Some(folder) = workspace.idle_folder() {
        std::fs::create_dir_all(folder)
            .map_err(|err| AppError::Runtime(format!("create {}: {err}", folder.display())))?;
    }
    Ok(workspace.cwd().to_path_buf())
}
