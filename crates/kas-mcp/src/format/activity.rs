//! Short text for coordinator `get_agent_activity`.

use super::agent::{SessionNote, format_waiting_limit, noted_status};
use super::commands::{format_command_progress, format_command_run};
use super::events::format_tool_status;
use kas_app::AgentActivity;
use kas_domain::{AgentStatus, Report, ReportOutcome};
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

/// Formats an activity snapshot as short lines (token economy).
#[must_use]
pub(crate) fn format_agent_activity(
    activity: &AgentActivity,
    last_report: Option<&Report>,
    local_offset: UtcOffset,
    session: SessionNote,
) -> String {
    let mut lines = vec![status_line(activity, local_offset, session)];
    lines.push(task_line(activity));
    lines.push(turn_line(activity));
    for call in activity.tool_calls() {
        lines.push(format!(
            "tool: {} [{}]",
            call.title(),
            format_tool_status(call.status())
        ));
    }
    if activity.commands().is_empty() {
        lines.push("commands: none".into());
    } else {
        lines.push("commands:".into());
        for command in activity.commands() {
            lines.push(command_line(command));
        }
    }
    lines.push(last_report_line(last_report));
    lines.join("\n")
}

fn outcome_label(outcome: ReportOutcome) -> &'static str {
    match outcome {
        ReportOutcome::Failed => "failed",
        ReportOutcome::Crashed => "crashed",
        ReportOutcome::Blocked => "blocked",
        ReportOutcome::Completed => "completed",
    }
}

fn last_report_line(report: Option<&Report>) -> String {
    let Some(report) = report else {
        return "last report: none".into();
    };
    let outcome = outcome_label(report.outcome());
    let task = report.task().map_or_default(|id| format!(" {id}"));
    let summary: String = report.summary().chars().take(80).collect();
    format!(
        "last report: {outcome}{task} {} — {summary}",
        rfc3339(report.created_at())
    )
}

fn status_line(activity: &AgentActivity, local_offset: UtcOffset, session: SessionNote) -> String {
    let agent = activity.agent();
    let status = match agent.status() {
        AgentStatus::WaitingPermission => match activity.permission_id() {
            Some(id) => format!("waiting_permission id={id}"),
            None => "waiting_permission".into(),
        },
        AgentStatus::WaitingLimit { resets_at, .. } => {
            format_waiting_limit(*resets_at, activity.next_check_at(), local_offset)
        }
        AgentStatus::Idle => format!("idle with {} unread", activity.unread()),
        AgentStatus::Asleep => "asleep (wakes on next message)".into(),
        other => other.name().to_owned(),
    };
    let status = noted_status(agent.status(), status, session);
    format!("agent {} id={} status={status}", agent.name(), agent.id())
}

fn task_line(activity: &AgentActivity) -> String {
    match activity.task() {
        Some(task) => format!(
            "task: {} {} {}",
            task.id(),
            task.title(),
            task.status().name()
        ),
        None => "task: none".into(),
    }
}

fn turn_line(activity: &AgentActivity) -> String {
    match activity.turn_started_at() {
        Some(at) => format!("turn started: {}", rfc3339(at)),
        None => "turn: none".into(),
    }
}

fn command_line(command: &kas_app::ActivityCommand) -> String {
    let mut line = format!(
        "  {} elapsed={}s",
        format_command_run(command.run()),
        command.elapsed_secs()
    );
    if let Some(progress) = command.run().progress() {
        line.push(' ');
        line.push_str(&format_command_progress(progress));
    }
    line
}

/// RFC 3339 time, or Unix seconds when formatting fails.
pub(crate) fn rfc3339(at: OffsetDateTime) -> String {
    at.format(&Rfc3339)
        .unwrap_or_else(|_| at.unix_timestamp().to_string())
}
