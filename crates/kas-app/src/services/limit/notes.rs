//! Coordinator system notes for limit start and recovery.

use crate::MailboxService;
use kas_domain::{
    Agent, AgentId, AgentKind, LimitKind, MessageKind, ProviderId, Recipient, Sender,
};
use time::{OffsetDateTime, UtcOffset};

/// Builds the start-of-limit note body (first line + waiting agent names).
#[must_use]
pub(super) fn start_body(
    provider_display: &str,
    kind: LimitKind,
    resets_at: Option<OffsetDateTime>,
    local_offset: UtcOffset,
    waiting_names: &[String],
) -> String {
    let kind_words = kind_words(kind);
    let timing = match resets_at {
        Some(at) => {
            let local = at.to_offset(local_offset);
            format!("resumes at {:02}:{:02}", local.hour(), local.minute())
        }
        None => "checking again in 5 min".to_owned(),
    };
    let header = format!("{provider_display} limit reached ({kind_words}) · {timing}");
    if waiting_names.is_empty() {
        header
    } else {
        format!("{header}\n{}", waiting_names.join(", "))
    }
}

/// Builds the recovery note body.
#[must_use]
pub(super) fn recovery_body(provider_display: &str, resumed: u32) -> String {
    format!("{provider_display} limit reset · resumed {resumed} agents.")
}

pub(super) fn kind_words(kind: LimitKind) -> &'static str {
    match kind {
        LimitKind::Window5h => "5-hour window",
        LimitKind::Weekly => "weekly limit",
        LimitKind::RateLimit => "rate limit",
        LimitKind::Unknown => "usage limit",
    }
}

/// Posts a system note to the project coordinator; `warn`s and ignores failures.
pub(super) async fn notify_project_coordinator(
    mailbox: &MailboxService,
    project_agents: &[Agent],
    body: String,
) {
    let Some(coordinator) = project_agents
        .iter()
        .find(|agent| agent.kind() == AgentKind::Coordinator)
    else {
        return;
    };
    let subject = body
        .lines()
        .next()
        .unwrap_or("limit")
        .chars()
        .take(80)
        .collect::<String>();
    let to = Recipient::Agent {
        id: coordinator.id(),
    };
    match mailbox
        .send(
            crate::ProjectScope::Project(coordinator.project_id()),
            coordinator.project_id(),
            Sender::System,
            to,
            MessageKind::Note,
            subject,
            body,
            None,
        )
        .await
    {
        Ok(_) => {}
        Err(err) => tracing::warn!(%err, "limit coordinator note failed"),
    }
}

/// Resolves display name from provider catalog rows, falling back to the id.
#[must_use]
pub(super) fn provider_display(catalog: &[(ProviderId, String)], provider: &ProviderId) -> String {
    catalog
        .iter()
        .find(|(id, _)| id == provider)
        .map_or_else(|| provider.to_string(), |(_, name)| name.clone())
}

/// Waiting agent names in timer order.
pub(super) fn waiting_names(agents: &[Agent], order: &[AgentId]) -> Vec<String> {
    order
        .iter()
        .filter_map(|id| {
            agents
                .iter()
                .find(|agent| agent.id() == *id)
                .map(|agent| agent.name().as_str().to_owned())
        })
        .collect()
}
