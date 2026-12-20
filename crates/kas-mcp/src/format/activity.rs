//! Short text for coordinator `get_agent_activity`.

use super::agent::format_waiting_limit;
use super::commands::{format_command_progress, format_command_run};
use super::events::format_tool_status;
use kas_app::AgentActivity;
use kas_domain::AgentStatus;
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

/// Formats an activity snapshot as short lines (token economy).
#[must_use]
pub(crate) fn format_agent_activity(activity: &AgentActivity, local_offset: UtcOffset) -> String {
    let mut lines = vec![status_line(activity, local_offset)];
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
    lines.push("last report: n/a".into());
    lines.join("\n")
}

fn status_line(activity: &AgentActivity, local_offset: UtcOffset) -> String {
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
        other => other.name().to_owned(),
    };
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

fn rfc3339(at: OffsetDateTime) -> String {
    at.format(&Rfc3339)
        .unwrap_or_else(|_| at.unix_timestamp().to_string())
}
