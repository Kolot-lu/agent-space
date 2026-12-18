//! [`LimitService`] wiring: bus subscription and 30 s tick loop.

use kas_app::{AgentService, AppEvent, Deps, EventBus, EventStream, LimitService, MailboxService};
use kas_domain::AgentStatus;
use std::sync::Arc;
use std::time::Duration;
use time::UtcOffset;

/// Builds [`LimitService`], subscribes to limit hits, and starts the tick loop.
pub(super) fn wire_limit_service(
    deps: &Deps,
    agents: Arc<AgentService>,
    mailbox: Arc<MailboxService>,
    local_offset: UtcOffset,
) -> Arc<LimitService> {
    let limits = LimitService::new(deps.clone(), agents, mailbox, local_offset);
    spawn_limit_bus(Arc::clone(&limits), Arc::clone(&deps.bus));
    spawn_limit_tick_loop(Arc::clone(&limits));
    limits
}

fn spawn_limit_bus(limits: Arc<LimitService>, bus: Arc<dyn EventBus>) {
    tokio::spawn(async move {
        let mut stream = bus.subscribe();
        while let Some(event) = EventStream::next(stream.as_mut()).await {
            let AppEvent::AgentSaved { agent } = event else {
                continue;
            };
            let AgentStatus::WaitingLimit { resets_at, .. } = agent.status() else {
                continue;
            };
            let kind = limits.latest_limit_kind(agent.id()).await;
            if let Err(err) = limits.on_limit_hit(agent.id(), kind, *resets_at).await {
                tracing::warn!(agent = %agent.id(), %err, "limit on_limit_hit failed");
            }
        }
    });
}

fn spawn_limit_tick_loop(limits: Arc<LimitService>) {
    tokio::spawn(async move {
        if let Err(err) = limits.tick().await {
            tracing::warn!(%err, "limit tick on start failed");
        }
        let mut ticker = tokio::time::interval(Duration::from_secs(30));
        ticker.tick().await; // skip immediate tick (already ran above)
        loop {
            ticker.tick().await;
            if let Err(err) = limits.tick().await {
                tracing::warn!(%err, "limit tick failed");
            }
        }
    });
}
