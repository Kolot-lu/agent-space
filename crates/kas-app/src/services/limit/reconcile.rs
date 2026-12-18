//! Timer reconciliation against live agent statuses.

use super::probe::unknown_timer;
use super::service::LimitService;
use crate::AppResult;
use kas_domain::{AgentId, AgentStatus};
use std::collections::HashSet;

impl LimitService {
    pub(super) async fn reconcile(&self) -> AppResult<()> {
        let now = self.deps.clock.now();
        let all_agents = self.list_all_agents().await?;
        let mut timers = self.deps.limit_timers.list().await?;
        let probing = self.probing_snapshot();

        for state in &mut timers {
            let probe = probing.get(&state.provider).copied();
            state.agents.retain(|id| {
                Some(*id) == probe || super::agents::is_waiting_on_limit(&all_agents, *id)
            });
        }

        for state in &timers {
            if state.agents.is_empty() {
                self.deps.limit_timers.delete(&state.provider).await?;
            } else {
                self.deps.limit_timers.save(state).await?;
            }
        }

        let mut covered: HashSet<AgentId> = HashSet::new();
        let timers = self.deps.limit_timers.list().await?;
        for state in &timers {
            covered.extend(state.agents.iter().copied());
        }
        for agent in &all_agents {
            let AgentStatus::WaitingLimit { provider, .. } = agent.status() else {
                continue;
            };
            if covered.contains(&agent.id()) {
                continue;
            }
            if let Some(mut state) = self.deps.limit_timers.get(provider).await? {
                if !state.agents.contains(&agent.id()) {
                    state.agents.push(agent.id());
                    self.deps.limit_timers.save(&state).await?;
                }
            } else {
                let state = unknown_timer(provider.clone(), agent.id(), now);
                self.deps.limit_timers.save(&state).await?;
            }
        }
        Ok(())
    }
}
