//! Agent one-line summaries and status labels.

use kas_app::LimitState;
use kas_domain::{Agent, AgentKind, AgentStatus, TokenUsage};
use time::{OffsetDateTime, UtcOffset};

/// One-line agent summary (plain status labels; no limit timer lookup).
#[must_use]
pub(crate) fn format_agent(agent: &Agent) -> String {
    format_agent_at(agent, None, UtcOffset::UTC)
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
    let line = format_agent_at(agent, next_check, local_offset);
    let status = format_agent_status(agent.status(), next_check, local_offset);
    let noted = match (session, agent.status()) {
        (SessionNote::Queued(position), AgentStatus::Created | AgentStatus::Asleep) => {
            format!("queued for a session slot (#{position})")
        }
        (SessionNote::LimitAsleep, AgentStatus::WaitingLimit { .. }) => {
            format!(
                "{} · asleep",
                status.replace("waiting_limit", "waiting for limit")
            )
        }
        _ => return line,
    };
    line.replacen(&format!("status={status} "), &format!("status={noted} "), 1)
}

fn format_agent_at(
    agent: &Agent,
    next_check_at: Option<OffsetDateTime>,
    local_offset: UtcOffset,
) -> String {
    format!(
        "{} id={} status={} role={} kind={} tokens={}",
        agent.name(),
        agent.id(),
        format_agent_status(agent.status(), next_check_at, local_offset),
        agent.role(),
        format_agent_kind(agent.kind()),
        format_tokens(agent.token_usage())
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

pub(crate) fn format_tokens(usage: TokenUsage) -> String {
    format!("{}", usage.total())
}
