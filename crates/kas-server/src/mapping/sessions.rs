//! Agent session policy, live-session slots and prompt delivery DTOs.

use super::time::unix_millis;
use kas_app::ports as app;
use kas_domain::AgentId;
use kas_protocol as wire;

/// Maps the stored session policy onto the wire.
#[must_use]
pub(crate) fn session_policy(policy: &app::SessionPolicy) -> wire::SessionPolicy {
    wire::SessionPolicy {
        worker_idle_minutes: policy.worker_idle_minutes,
        coordinator_idle_minutes: policy.coordinator_idle_minutes,
        sleep_on_task_done: policy.sleep_on_task_done,
        live_cap: match policy.live_cap {
            app::LiveCap::Auto => wire::LiveCap::Auto,
            app::LiveCap::Manual { cap } => wire::LiveCap::Manual { cap },
        },
    }
}

/// Maps a wire session policy into the app type (validated by the service).
#[must_use]
pub(crate) fn session_policy_in(policy: wire::SessionPolicy) -> app::SessionPolicy {
    app::SessionPolicy {
        worker_idle_minutes: policy.worker_idle_minutes,
        coordinator_idle_minutes: policy.coordinator_idle_minutes,
        sleep_on_task_done: policy.sleep_on_task_done,
        live_cap: match policy.live_cap {
            wire::LiveCap::Auto => app::LiveCap::Auto,
            wire::LiveCap::Manual { cap } => app::LiveCap::Manual { cap },
        },
    }
}

/// Maps the slots snapshot onto the wire.
#[must_use]
pub(crate) fn session_slots(view: &app::SessionSlotsView) -> wire::SessionSlots {
    wire::SessionSlots {
        live: view.live,
        cap: view.cap,
        queued: view.queued.iter().map(queued_start).collect(),
        asleep: view.asleep,
        asleep_with_limit: agent_ids(&view.asleep_with_limit),
        kept_awake: agent_ids(&view.kept_awake),
    }
}

/// Maps what happened to a prompt onto the wire.
#[must_use]
pub(crate) fn prompt_delivery(delivery: app::PromptDelivery) -> wire::PromptDelivery {
    match delivery {
        app::PromptDelivery::Sent => wire::PromptDelivery::Sent,
        app::PromptDelivery::Queued { position } => wire::PromptDelivery::Queued { position },
        app::PromptDelivery::Steered => wire::PromptDelivery::Steered,
        app::PromptDelivery::QueuedForTurn { id, position } => {
            wire::PromptDelivery::QueuedForTurn {
                prompt: wire::QueuedPromptId::new(id.to_string()),
                position,
            }
        }
    }
}

/// Maps a queued prompt onto the wire.
#[must_use]
pub(crate) fn queued_prompt(prompt: &kas_domain::QueuedPrompt) -> wire::QueuedPromptDto {
    wire::QueuedPromptDto {
        id: wire::QueuedPromptId::new(prompt.id().to_string()),
        agent: wire::AgentId::new(prompt.agent().to_string()),
        text: prompt.text().to_owned(),
        attachments: prompt
            .attachments()
            .iter()
            .map(|id| super::ids::attachment_id_out(*id))
            .collect(),
        created_at: unix_millis(prompt.created_at()),
    }
}

fn queued_start(entry: &app::QueuedStartView) -> wire::QueuedStart {
    wire::QueuedStart {
        agent: wire::AgentId::new(entry.agent.to_string()),
        project: wire::ProjectId::new(entry.project.to_string()),
        kind: match entry.kind {
            app::QueuedKind::Spawn => wire::QueuedStartKind::Spawn,
            app::QueuedKind::Wake => wire::QueuedStartKind::Wake,
        },
        since: unix_millis(entry.since),
        has_prompt: entry.has_prompt,
    }
}

fn agent_ids(ids: &[AgentId]) -> Vec<wire::AgentId> {
    ids.iter()
        .map(|id| wire::AgentId::new(id.to_string()))
        .collect()
}
