//! Update drain: refuse new work while running turns finish, and the post-update resume step.

use super::AgentService;
use crate::ports::{ProviderAvailability, ResumeEntry};
use crate::{AppError, AppResult};
use kas_domain::{AgentId, AgentStatus};

/// Prompt sent to every agent resumed after an update.
pub const UPDATE_RESUME_PROMPT: &str = "The app was updated. Continue where you left off.";

/// Outcome of [`AgentService::resume_after_update`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateResume {
    /// Agents that got the resume prompt.
    pub resumed: Vec<AgentId>,
    /// Listed agents that were not started.
    pub not_resumed: Vec<AgentId>,
}

/// Whether a status counts as "busy": a turn is starting, running or being cancelled, or a
/// permission is pending. Provider limits are not busy: they can last hours.
#[must_use]
pub fn is_busy_status(status: &AgentStatus) -> bool {
    matches!(
        status,
        AgentStatus::Starting
            | AgentStatus::Running
            | AgentStatus::WaitingPermission
            | AgentStatus::Pausing
    )
}

impl AgentService {
    /// Ids of every busy agent (see [`is_busy_status`]).
    ///
    /// # Errors
    /// Returns storage failures while listing projects or agents.
    pub async fn busy_agents(&self) -> AppResult<Vec<AgentId>> {
        let mut busy = Vec::new();
        for project in self.deps.projects.list().await? {
            for agent in self.deps.agents.list_by_project(project.id()).await? {
                if is_busy_status(agent.status()) {
                    busy.push(agent.id());
                }
            }
        }
        Ok(busy)
    }

    /// Starts the drain: new prompts, spawns, resumes and restarts fail with
    /// [`AppError::Busy`] while running turns continue. Busy agents go on the resume list.
    /// Idempotent. Returns the busy agents.
    ///
    /// # Errors
    /// Returns storage failures while listing agents; the flag is then left unchanged.
    pub async fn begin_drain(&self) -> AppResult<Vec<AgentId>> {
        let busy = self.busy_agents().await?;
        let mut state = super::lock(&self.drain);
        let list = state.get_or_insert_with(Vec::new);
        for id in &busy {
            if !list.contains(id) {
                list.push(*id);
            }
        }
        Ok(busy)
    }

    /// Clears the drain flag and the resume list, then starts the agents queued meanwhile.
    pub async fn end_drain(&self) {
        *super::lock(&self.drain) = None;
        self.pump_queue().await;
    }

    /// Whether the drain flag is set.
    #[must_use]
    pub fn is_draining(&self) -> bool {
        super::lock(&self.drain).is_some()
    }

    /// Agents the drain is still waiting for (the busy ones).
    ///
    /// # Errors
    /// Returns storage failures while listing agents.
    pub async fn waiting_for(&self) -> AppResult<Vec<AgentId>> {
        self.busy_agents().await
    }

    /// The agents to resume after the restart, with their provider sessions. Agents without a
    /// recorded session cannot be resumed and are left out.
    ///
    /// # Errors
    /// Returns storage failures while loading agents.
    pub async fn drain_resume_list(&self) -> AppResult<Vec<ResumeEntry>> {
        let ids = super::lock(&self.drain).clone().unwrap_or_default();
        let mut entries = Vec::new();
        for id in ids {
            let Some(agent) = self.deps.agents.get(id).await? else {
                continue;
            };
            if let Some(session) = agent.session_id() {
                entries.push(ResumeEntry {
                    agent_id: id,
                    session_id: session.clone(),
                });
            }
        }
        Ok(entries)
    }

    /// Fails with [`AppError::Busy`] while draining and remembers `agent` for the resume list.
    pub(super) fn refuse_while_draining(&self, agent: Option<AgentId>) -> AppResult<()> {
        let mut state = super::lock(&self.drain);
        let Some(list) = state.as_mut() else {
            return Ok(());
        };
        if let Some(id) = agent
            && !list.contains(&id)
        {
            list.push(id);
        }
        Err(AppError::Busy("update in progress".to_owned()))
    }

    /// Startup step after [`Self::recover_after_crash`]: every listed agent that is
    /// [`AgentStatus::Asleep`], has a session and whose provider is usable is restarted and
    /// gets [`UPDATE_RESUME_PROMPT`]; the others (stopped by the user among them) are reported in
    /// [`UpdateResume::not_resumed`]. One failure never stops the rest.
    pub async fn resume_after_update(&self, entries: &[ResumeEntry]) -> UpdateResume {
        let mut out = UpdateResume::default();
        for entry in entries {
            let id = entry.agent_id;
            match self.resume_one_after_update(id).await {
                Ok(()) => out.resumed.push(id),
                Err(reason) => {
                    tracing::info!(agent_id = %id, %reason, "agent not resumed after update");
                    out.not_resumed.push(id);
                }
            }
        }
        out
    }

    async fn resume_one_after_update(&self, id: AgentId) -> Result<(), String> {
        let agent = self.load_agent(id).await.map_err(|err| err.to_string())?;
        if !matches!(agent.status(), AgentStatus::Asleep) {
            return Err(format!("status is {}", agent.status().name()));
        }
        let provider = &agent.model().provider;
        let unusable =
            self.deps.connector.providers().iter().any(|info| {
                &info.id == provider && info.availability == ProviderAvailability::Planned
            });
        if unusable {
            return Err("provider cannot resume sessions".to_owned());
        }
        self.restart(id).await.map_err(|err| err.to_string())?;
        self.prompt_session(
            id,
            crate::ports::PromptInput::text(UPDATE_RESUME_PROMPT),
            false,
        )
        .await
        .map(|_| ())
        .map_err(|err| err.to_string())
    }
}
