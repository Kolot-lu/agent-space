//! Probe selection, judgment and staggered follow-up resumes.

use super::delay::Delay;
use super::notes::recovery_body;
use super::service::LimitService;
use super::timing::{
    CONTINUE_PROMPT, FOLLOW_UP_GAP, RESET_GRACE_SECS, backoff_minutes, later_reset,
};
use crate::ports::LimitState;
use crate::{AgentService, AppResult};
use kas_domain::{Agent, AgentId, AgentKind, AgentStatus, LimitKind, ProviderId};
use std::sync::Arc;
use time::{Duration as TimeDuration, OffsetDateTime};

impl LimitService {
    pub(super) fn pick_probe(agents_meta: &[Agent], order: &[AgentId]) -> Option<AgentId> {
        let waiting: Vec<&Agent> = order
            .iter()
            .filter_map(|id| {
                agents_meta
                    .iter()
                    .find(|agent| agent.id() == *id)
                    .filter(|agent| matches!(agent.status(), AgentStatus::WaitingLimit { .. }))
            })
            .collect();
        waiting
            .iter()
            .find(|agent| agent.kind() == AgentKind::Coordinator)
            .or_else(|| waiting.first())
            .map(|agent| agent.id())
    }

    pub(super) async fn start_probe(&self, provider: &ProviderId, probe: AgentId) -> AppResult<()> {
        let result = self
            .agents
            .resume_after_limit(probe, CONTINUE_PROMPT.to_owned())
            .await;
        self.set_probing(provider.clone(), probe);
        if let Err(err) = result {
            tracing::warn!(%provider, %probe, %err, "limit probe resume failed");
        }
        Ok(())
    }

    pub(super) async fn judge_probe(
        &self,
        state: &LimitState,
        probe: AgentId,
        now: OffsetDateTime,
        all_agents: &[Agent],
    ) -> AppResult<()> {
        let Some(agent) = all_agents.iter().find(|a| a.id() == probe) else {
            self.clear_probing(&state.provider);
            return Ok(());
        };
        match agent.status() {
            AgentStatus::Running | AgentStatus::Idle => {
                self.on_probe_success(state, probe, all_agents).await
            }
            AgentStatus::WaitingLimit { resets_at, .. } => {
                self.on_probe_still_limited(state, *resets_at, now).await
            }
            AgentStatus::Failed { .. } | AgentStatus::Paused | AgentStatus::Stopped => {
                self.drop_agent_from_timer(&state.provider, probe).await?;
                self.clear_probing(&state.provider);
                Ok(())
            }
            _ => {
                self.clear_probing(&state.provider);
                Ok(())
            }
        }
    }

    async fn on_probe_success(
        &self,
        state: &LimitState,
        probe: AgentId,
        all_agents: &[Agent],
    ) -> AppResult<()> {
        self.clear_probing(&state.provider);
        let rest: Vec<AgentId> = state
            .agents
            .iter()
            .copied()
            .filter(|id| *id != probe)
            .filter(|id| super::agents::is_waiting_on_limit(all_agents, *id))
            .collect();
        let resumed = 1u32.saturating_add(u32::try_from(rest.len()).unwrap_or(u32::MAX));
        let display = self.provider_label(&state.provider);
        let body = recovery_body(&display, resumed);
        self.notify_affected_projects(all_agents, &state.agents, body)
            .await;
        self.deps.limit_timers.delete(&state.provider).await?;
        let agents = Arc::clone(&self.agents);
        let delay = Arc::clone(&self.delay);
        tokio::spawn(async move {
            follow_up_resumes(agents, delay, rest).await;
        });
        Ok(())
    }

    async fn on_probe_still_limited(
        &self,
        state: &LimitState,
        agent_resets: Option<OffsetDateTime>,
        now: OffsetDateTime,
    ) -> AppResult<()> {
        self.clear_probing(&state.provider);
        let delay_attempt = state.attempt;
        let attempt = state.attempt.saturating_add(1);
        let resets_at = later_reset(state.resets_at, agent_resets);
        let next_check_at = match resets_at {
            Some(at) => at + TimeDuration::seconds(RESET_GRACE_SECS),
            None => now + TimeDuration::minutes(backoff_minutes(delay_attempt)),
        };
        let updated = LimitState {
            provider: state.provider.clone(),
            kind: state.kind,
            resets_at,
            next_check_at,
            attempt,
            agents: state.agents.clone(),
        };
        self.deps.limit_timers.save(&updated).await
    }

    pub(super) async fn drop_agent_from_timer(
        &self,
        provider: &ProviderId,
        agent: AgentId,
    ) -> AppResult<()> {
        let Some(mut state) = self.deps.limit_timers.get(provider).await? else {
            return Ok(());
        };
        state.agents.retain(|id| *id != agent);
        if state.agents.is_empty() {
            self.deps.limit_timers.delete(provider).await
        } else {
            self.deps.limit_timers.save(&state).await
        }
    }
}

async fn follow_up_resumes(agents: Arc<AgentService>, delay: Arc<dyn Delay>, rest: Vec<AgentId>) {
    for (index, id) in rest.into_iter().enumerate() {
        if index > 0 {
            delay.wait(FOLLOW_UP_GAP).await;
        }
        if let Err(err) = agents
            .resume_after_limit(id, CONTINUE_PROMPT.to_owned())
            .await
        {
            tracing::warn!(%id, %err, "limit follow-up resume failed");
        }
    }
}

/// Shared helper for reconcile when building an unknown-reset timer.
#[must_use]
pub(super) fn unknown_timer(
    provider: ProviderId,
    agent: AgentId,
    now: OffsetDateTime,
) -> LimitState {
    LimitState {
        provider,
        kind: LimitKind::Unknown,
        resets_at: None,
        next_check_at: now + TimeDuration::minutes(backoff_minutes(0)),
        attempt: 0,
        agents: vec![agent],
    }
}
