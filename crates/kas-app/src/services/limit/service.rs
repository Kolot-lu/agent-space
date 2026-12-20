//! [`LimitService`] hit / list / tick / resume-now use cases.

use super::delay::{Delay, TokioDelay};
use super::notes::{self, start_body};
use super::timing::{later_reset, merge_kind, new_timer, next_check_for};
use crate::ports::LimitState;
use crate::{AgentService, AppError, AppResult, Deps, MailboxService, ProjectScope};
use kas_domain::{Agent, AgentId, AgentStatus, LimitKind, ProjectId, ProviderId};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use time::{OffsetDateTime, UtcOffset};

pub use super::timing::{
    BACKOFF_MINUTES, CONTINUE_PROMPT, FOLLOW_UP_GAP, RESET_GRACE_SECS as RESET_GRACE,
};

/// Schedules and probes provider limit timers, then resumes waiting agents.
pub struct LimitService {
    pub(super) deps: Deps,
    pub(super) agents: Arc<AgentService>,
    pub(super) mailbox: Arc<MailboxService>,
    pub(super) delay: Arc<dyn Delay>,
    local_offset: UtcOffset,
    probing: Mutex<HashMap<ProviderId, AgentId>>,
}

impl LimitService {
    /// Builds a service with tokio delays and the host local offset.
    #[must_use]
    pub fn new(
        deps: Deps,
        agents: Arc<AgentService>,
        mailbox: Arc<MailboxService>,
        local_offset: UtcOffset,
    ) -> Arc<Self> {
        Self::with_delay(deps, agents, mailbox, local_offset, Arc::new(TokioDelay))
    }

    /// Builds a service with an injectable delay (tests).
    #[must_use]
    pub fn with_delay(
        deps: Deps,
        agents: Arc<AgentService>,
        mailbox: Arc<MailboxService>,
        local_offset: UtcOffset,
        delay: Arc<dyn Delay>,
    ) -> Arc<Self> {
        Arc::new(Self {
            deps,
            agents,
            mailbox,
            delay,
            local_offset,
            probing: Mutex::new(HashMap::new()),
        })
    }

    /// Records a limit hit for `agent` (idempotent per agent).
    ///
    /// # Errors
    /// Returns storage failures, or [`AppError::NotFound`] when the agent is missing.
    pub async fn on_limit_hit(
        &self,
        agent: AgentId,
        kind: LimitKind,
        resets_at: Option<OffsetDateTime>,
    ) -> AppResult<()> {
        let loaded = self.load_agent(agent).await?;
        let provider = match loaded.status() {
            AgentStatus::WaitingLimit { provider, .. } => provider.clone(),
            _ => loaded.model().provider.clone(),
        };
        let now = self.deps.clock.now();
        let existing = self.deps.limit_timers.get(&provider).await?;
        if let Some(state) = &existing
            && state.agents.contains(&agent)
        {
            return Ok(());
        }
        let is_new = existing.is_none();
        let state = match existing {
            None => new_timer(provider.clone(), kind, resets_at, now, agent),
            Some(mut state) => {
                state.agents.push(agent);
                state.kind = merge_kind(state.kind, kind);
                state.resets_at = later_reset(state.resets_at, resets_at);
                state.next_check_at = next_check_for(state.resets_at, state.attempt, now);
                state
            }
        };
        self.deps.limit_timers.save(&state).await?;
        if is_new {
            self.post_start_note(&state).await;
        }
        Ok(())
    }

    /// Forces a probe for `agent` regardless of `next_check_at`.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] / [`AppError::Domain`] from resume, or storage failures.
    pub async fn resume_now(&self, scope: ProjectScope, agent: AgentId) -> AppResult<Agent> {
        let loaded = scope.check(self.load_agent(agent).await?)?;
        let AgentStatus::WaitingLimit { provider, .. } = loaded.status() else {
            return Err(AppError::Domain(
                kas_domain::DomainError::InvalidTransition {
                    machine: "agent",
                    from: loaded.status().name(),
                    command: "limit_reset",
                },
            ));
        };
        let provider = provider.clone();
        if self.deps.limit_timers.get(&provider).await?.is_none() {
            let now = self.deps.clock.now();
            let state = new_timer(provider.clone(), LimitKind::Unknown, None, now, agent);
            self.deps.limit_timers.save(&state).await?;
        }
        self.start_probe(&provider, agent).await?;
        self.load_agent(agent).await
    }

    /// Active limit timers (for UI / MCP).
    ///
    /// # Errors
    /// Returns storage failures.
    pub async fn list(&self) -> AppResult<Vec<LimitState>> {
        self.deps.limit_timers.list().await
    }

    /// Reconciles timers, judges in-flight probes, and starts due probes.
    ///
    /// # Errors
    /// Returns storage failures from timer or agent repos.
    pub async fn tick(&self) -> AppResult<()> {
        self.reconcile().await?;
        let now = self.deps.clock.now();
        let timers = self.deps.limit_timers.list().await?;
        let all_agents = self.list_all_agents().await?;
        for state in &timers {
            if let Some(probe) = self.probing_of(&state.provider) {
                self.judge_probe(state, probe, now, &all_agents).await?;
                continue;
            }
            if state.next_check_at > now {
                continue;
            }
            let Some(probe) = Self::pick_probe(&all_agents, &state.agents) else {
                continue;
            };
            self.start_probe(&state.provider, probe).await?;
        }
        Ok(())
    }

    async fn post_start_note(&self, state: &LimitState) {
        let all = match self.list_all_agents().await {
            Ok(agents) => agents,
            Err(err) => {
                tracing::warn!(%err, "limit start note: list agents failed");
                return;
            }
        };
        let names = notes::waiting_names(&all, &state.agents);
        let display = self.provider_name(&state.provider);
        let body = start_body(
            &display,
            state.kind,
            state.resets_at,
            self.local_offset,
            &names,
        );
        self.notify_affected_projects(&all, &state.agents, body)
            .await;
    }

    pub(super) async fn notify_affected_projects(
        &self,
        all_agents: &[Agent],
        waiting: &[AgentId],
        body: String,
    ) {
        let mut projects: HashSet<ProjectId> = HashSet::new();
        for id in waiting {
            if let Some(agent) = all_agents.iter().find(|a| a.id() == *id) {
                projects.insert(agent.project_id());
            }
        }
        for project in projects {
            let project_agents: Vec<Agent> = all_agents
                .iter()
                .filter(|a| a.project_id() == project)
                .cloned()
                .collect();
            notes::notify_project_coordinator(&self.mailbox, &project_agents, body.clone()).await;
        }
    }

    /// Resolves a catalog display name for `provider`, falling back to its id.
    #[must_use]
    pub fn provider_name(&self, provider: &ProviderId) -> String {
        let catalog: Vec<(ProviderId, String)> = self
            .deps
            .connector
            .providers()
            .into_iter()
            .map(|info| (info.id, info.display_name))
            .collect();
        notes::provider_display(&catalog, provider)
    }

    async fn load_agent(&self, id: AgentId) -> AppResult<Agent> {
        crate::services::lookup::not_found("agent", id.to_string(), self.deps.agents.get(id).await?)
    }

    pub(super) async fn list_all_agents(&self) -> AppResult<Vec<Agent>> {
        let mut out = Vec::new();
        for project in self.deps.projects.list().await? {
            let batch = self.deps.agents.list_by_project(project.id()).await?;
            out.extend(batch);
        }
        Ok(out)
    }

    pub(super) fn set_probing(&self, provider: ProviderId, agent: AgentId) {
        if let Ok(mut map) = self.probing.lock() {
            map.insert(provider, agent);
        }
    }

    pub(super) fn clear_probing(&self, provider: &ProviderId) {
        if let Ok(mut map) = self.probing.lock() {
            map.remove(provider);
        }
    }

    fn probing_of(&self, provider: &ProviderId) -> Option<AgentId> {
        self.probing
            .lock()
            .ok()
            .and_then(|map| map.get(provider).copied())
    }

    pub(super) fn probing_snapshot(&self) -> HashMap<ProviderId, AgentId> {
        self.probing.lock().map_or_default(|map| map.clone())
    }
}
