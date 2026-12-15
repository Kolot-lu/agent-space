//! In-memory [`EventLog`] fake.

use crate::AppResult;
use crate::ports::EventLog;
use crate::testing::util::lock;
use kas_domain::{AgentEvent, AgentEventKind, AgentId};
use std::collections::HashMap;
use std::sync::Mutex;
use time::OffsetDateTime;

#[derive(Default)]
struct AgentLog {
    events: Vec<AgentEvent>,
    last_seq: u64,
}

/// In-memory per-agent event log with independent sequence counters.
#[derive(Default)]
pub struct InMemoryEventLog {
    agents: Mutex<HashMap<AgentId, AgentLog>>,
}

impl InMemoryEventLog {
    /// Creates an empty event log.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Drops timelines for the given agents.
    pub fn delete_agents(&self, agents: &[AgentId]) {
        let mut map = lock(&self.agents);
        for agent in agents {
            map.remove(agent);
        }
    }
}

#[async_trait::async_trait]
impl EventLog for InMemoryEventLog {
    async fn append(
        &self,
        agent: AgentId,
        at: OffsetDateTime,
        kind: AgentEventKind,
    ) -> AppResult<AgentEvent> {
        let mut agents = lock(&self.agents);
        let log = agents.entry(agent).or_default();
        let seq = log.last_seq.saturating_add(1);
        log.last_seq = seq;
        let event = AgentEvent {
            agent_id: agent,
            seq,
            at,
            kind,
        };
        log.events.push(event.clone());
        Ok(event)
    }

    async fn tail(
        &self,
        agent: AgentId,
        after_seq: u64,
        limit: usize,
    ) -> AppResult<Vec<AgentEvent>> {
        let agents = lock(&self.agents);
        let Some(log) = agents.get(&agent) else {
            return Ok(Vec::new());
        };
        Ok(log
            .events
            .iter()
            .filter(|event| event.seq > after_seq)
            .take(limit)
            .cloned()
            .collect())
    }

    async fn last_seq(&self, agent: AgentId) -> AppResult<Option<u64>> {
        Ok(lock(&self.agents).get(&agent).map(|log| log.last_seq))
    }
}
