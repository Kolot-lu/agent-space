//! Agent one-line summaries and status labels.

use kas_app::{LimitState, QueuedStartView};
use kas_domain::{Agent, AgentId, AgentKind, AgentStatus, TokenUsage};
use time::{OffsetDateTime, UtcOffset};

/// One-line agent summary (plain status labels; no limit timer lookup).
#[must_use]
pub(crate) fn format_agent(agent: &Agent) -> String {
    format_agent_at(agent, None, UtcOffset::UTC, SessionNote::None)
}

/// Session facts `list_agents` adds to the status: queue position or a closed limit wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SessionNote {
    /// Nothing to add.
    None,
    /// Waiting for a session slot at this 1-based position.
    Queued(usize),
    /// Waiting on a limit with its session closed.
    LimitAsleep,
}

impl SessionNote {
    /// Note for `agent` from the start queue and whether its session is live.
    pub(crate) fn of(agent: AgentId, queued: &[QueuedStartView], live_session: bool) -> Self {
        if let Some(index) = queued.iter().position(|start| start.agent == agent) {
            Self::Queued(index + 1)
        } else if live_session {
            Self::None
        } else {
            Self::LimitAsleep
        }
    }
}

/// Status text with the session note applied (queued position, closed limit wait).
#[must_use]
pub(crate) fn noted_status(status: &AgentStatus, text: String, session: SessionNote) -> String {
    match (session, status) {
        (SessionNote::Queued(position), AgentStatus::Created | AgentStatus::Asleep) => {
            format!("queued for a session slot (#{position})")
        }
        (SessionNote::LimitAsleep, AgentStatus::WaitingLimit { .. }) => {
            format!(
                "{} · asleep",
                text.replace("waiting_limit", "waiting for limit")
            )
        }
        _ => text,
    }
}

/// One-line agent summary with limit wait times from active timers.
#[must_use]
pub(crate) fn format_agent_with_limits(
    agent: &Agent,
    limits: &[LimitState],
    local_offset: UtcOffset,
    session: SessionNote,
) -> String {
    let next_check = match agent.status() {
        AgentStatus::WaitingLimit { provider, .. } => limits
            .iter()
            .find(|state| &state.provider == provider)
            .map(|state| state.next_check_at),
        _ => None,
    };
    format_agent_at(agent, next_check, local_offset, session)
}

fn format_agent_at(
    agent: &Agent,
    next_check_at: Option<OffsetDateTime>,
    local_offset: UtcOffset,
    session: SessionNote,
) -> String {
    let status = format_agent_status(agent.status(), next_check_at, local_offset);
    format!(
        "{} id={} status={} role={} kind={} tokens={}",
        agent.name(),
        agent.id(),
        noted_status(agent.status(), status, session),
        agent.role(),
        format_agent_kind(agent.kind()),
        format_agent_tokens(agent.token_usage())
    )
}

fn format_agent_status(
    status: &AgentStatus,
    next_check_at: Option<OffsetDateTime>,
    local_offset: UtcOffset,
) -> String {
    match status {
        AgentStatus::Created => "created".into(),
        AgentStatus::Starting => "starting".into(),
        AgentStatus::Idle => "idle".into(),
        AgentStatus::Running => "running".into(),
        AgentStatus::Pausing => "pausing".into(),
        AgentStatus::Paused => "paused".into(),
        AgentStatus::WaitingPermission => "waiting_permission".into(),
        AgentStatus::WaitingLimit { resets_at, .. } => {
            format_waiting_limit(*resets_at, next_check_at, local_offset)
        }
        AgentStatus::Stopped => "stopped".into(),
        AgentStatus::Failed { .. } => "failed".into(),
        AgentStatus::Asleep => "asleep (wakes on next message)".into(),
    }
}

/// Status text for an agent waiting on a provider limit.
#[must_use]
pub(crate) fn format_waiting_limit(
    resets_at: Option<OffsetDateTime>,
    next_check_at: Option<OffsetDateTime>,
    local_offset: UtcOffset,
) -> String {
    match resets_at {
        Some(at) => format!("waiting for limit · resumes {}", hhmm(at, local_offset)),
        None => match next_check_at {
            Some(at) => format!(
                "waiting for limit · checking again {}",
                hhmm(at, local_offset)
            ),
            None => "waiting_limit".into(),
        },
    }
}

/// Note for an agent whose mail from another agent is held as a loop.
#[must_use]
pub(crate) fn format_held_mail(until: OffsetDateTime, local_offset: UtcOffset) -> String {
    format!("mail held until {}", hhmm(until, local_offset))
}

fn hhmm(at: OffsetDateTime, local_offset: UtcOffset) -> String {
    let local = at.to_offset(local_offset);
    format!("{:02}:{:02}", local.hour(), local.minute())
}

fn format_agent_kind(kind: AgentKind) -> &'static str {
    match kind {
        AgentKind::Coordinator => "coordinator",
        AgentKind::Worker => "worker",
    }
}

/// Tokens an agent has reported. A provider that never reports usage leaves the
/// total at zero, and `unknown` tells that apart from a real count.
fn format_agent_tokens(usage: TokenUsage) -> String {
    if usage.total() == 0 {
        "unknown".to_owned()
    } else {
        format_tokens(usage)
    }
}

pub(crate) fn format_tokens(usage: TokenUsage) -> String {
    format!("{}", usage.total())
}
