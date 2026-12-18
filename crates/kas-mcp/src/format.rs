//! Short text formatting for MCP tool results.

use kas_app::ports::{CommandLimits, SystemLoad};
use kas_app::{AppError, LimitState, ModelCatalogView, ModelOption, ProviderHealth, ProviderInfo};
use kas_domain::{
    Agent, AgentEvent, AgentEventKind, AgentKind, AgentStatus, CommandProgress, CommandRun,
    CommandStatus, Message, MessageKind, ModelChoice, ModelDefaults, PermissionRequest, Project,
    QueueReason, Sender, StopReason, Task, TaskStatus, TokenUsage, ToolCallStatus, ToolKind,
};
use rmcp::{ErrorData as McpError, model::CallToolResult, model::ContentBlock};
use time::{OffsetDateTime, UtcOffset};

/// Successful short text result.
#[must_use]
pub(crate) fn text_ok(text: impl Into<String>) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(text.into())])
}

/// Tool-level error as short text (still a `CallToolResult`, not a protocol error).
#[must_use]
pub(crate) fn text_err(text: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(text.into())])
}

/// Maps [`AppError`] into a short tool error result.
#[must_use]
pub(crate) fn app_err(err: &AppError) -> CallToolResult {
    text_err(format!("error: {err}"))
}

/// Maps an [`AppResult`] into a tool result via `ok`, or [`app_err`] on failure.
#[must_use]
pub(crate) fn map_app_result<T>(
    result: Result<T, AppError>,
    ok: impl FnOnce(T) -> CallToolResult,
) -> CallToolResult {
    match result {
        Ok(value) => ok(value),
        Err(err) => app_err(&err),
    }
}

/// Joined formatted lines, or `empty` when there are none.
#[must_use]
pub(crate) fn text_lines_or_empty(
    empty: &str,
    lines: impl IntoIterator<Item = String>,
) -> CallToolResult {
    let lines: Vec<String> = lines.into_iter().collect();
    if lines.is_empty() {
        text_ok(empty)
    } else {
        text_ok(lines.join("\n"))
    }
}

/// Maps a list `AppResult` into joined lines (or `empty` / [`app_err`]).
#[must_use]
pub(crate) fn map_app_list<T>(
    result: Result<Vec<T>, AppError>,
    empty: &str,
    format: impl Fn(&T) -> String,
) -> CallToolResult {
    map_app_result(result, |items| {
        text_lines_or_empty(empty, items.iter().map(format))
    })
}

/// Invalid tool arguments.
#[must_use]
pub(crate) fn bad_args(message: impl Into<String>) -> McpError {
    McpError::invalid_params(message.into(), None)
}

/// One-line agent summary (plain status labels; no limit timer lookup).
#[must_use]
pub(crate) fn format_agent(agent: &Agent) -> String {
    format_agent_at(agent, None, UtcOffset::UTC)
}

/// One-line agent summary with limit wait times from active timers.
#[must_use]
pub(crate) fn format_agent_with_limits(
    agent: &Agent,
    limits: &[LimitState],
    local_offset: UtcOffset,
) -> String {
    let next_check = match agent.status() {
        AgentStatus::WaitingLimit { provider, .. } => limits
            .iter()
            .find(|state| &state.provider == provider)
            .map(|state| state.next_check_at),
        _ => None,
    };
    format_agent_at(agent, next_check, local_offset)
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

/// One-line task summary.
#[must_use]
pub(crate) fn format_task(task: &Task) -> String {
    let assignee = task
        .assignee()
        .map_or_else(|| "-".into(), |id| id.to_string());
    format!(
        "{} id={} status={} role={} assignee={}",
        task.title(),
        task.id(),
        format_task_status(task.status()),
        task.role(),
        assignee
    )
}

/// One-line message summary (body truncated).
#[must_use]
pub(crate) fn format_message(message: &Message) -> String {
    let body = truncate(message.body(), 120);
    format!(
        "id={} kind={} from={} subject={} body={}",
        message.id(),
        format_message_kind(message.kind()),
        format_sender(message.from()),
        message.subject(),
        body
    )
}

/// One-line permission request.
#[must_use]
pub(crate) fn format_permission(request: &PermissionRequest) -> String {
    format!(
        "id={} agent={} tool={} desc={}",
        request.id(),
        request.agent_id(),
        request.tool_title(),
        truncate(request.description(), 80)
    )
}

/// Short project overview line.
#[must_use]
pub(crate) fn format_project_overview(project: &Project) -> String {
    let repos = project
        .repos()
        .iter()
        .map(|repo| format!("{}@{}", repo.name(), repo.path().display()))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "project {} id={} repos=[{}]",
        project.name(),
        project.id(),
        repos
    )
}

/// Short icon label for tool output.
#[must_use]
pub(crate) fn format_icon(icon: &kas_domain::ProjectIcon) -> String {
    match icon {
        kas_domain::ProjectIcon::Monogram => "monogram".into(),
        kas_domain::ProjectIcon::Emoji { emoji, color } => {
            format!("emoji {emoji} {}", color.as_str())
        }
        kas_domain::ProjectIcon::Image { file } => format!("image {file}"),
    }
}

/// One-line agent timeline event.
#[must_use]
pub(crate) fn format_agent_event(event: &AgentEvent) -> String {
    format!("seq={} {}", event.seq, format_agent_event_kind(&event.kind))
}

/// One-line provider summary for `list_providers`.
#[must_use]
pub(crate) fn format_provider(info: &ProviderInfo, health: &ProviderHealth) -> String {
    let signed_in = match health.logged_in {
        Some(true) => "yes",
        Some(false) => "no",
        None => "unknown",
    };
    let version = health.version.as_deref().unwrap_or("-");
    format!(
        "{} installed={} signed_in={signed_in} version={version}",
        info.id, health.installed
    )
}

/// One-line model catalog entry.
#[must_use]
pub(crate) fn format_model_option(model: &ModelOption) -> String {
    let efforts = if model.reasoning_efforts.is_empty() {
        String::new()
    } else {
        let list = model
            .reasoning_efforts
            .iter()
            .map(kas_domain::ReasoningEffort::as_str)
            .collect::<Vec<_>>()
            .join(",");
        format!(" efforts=[{list}]")
    };
    format!("{}{efforts}", model.id)
}

/// Formats a provider catalog view.
#[must_use]
pub(crate) fn format_model_catalog(view: &ModelCatalogView) -> String {
    let models = view
        .models
        .iter()
        .map(format_model_option)
        .collect::<Vec<_>>()
        .join("; ");
    format!("provider={} models=[{models}]", view.provider)
}

/// Formats project model settings (defaults, roles, resolved).
#[must_use]
pub(crate) fn format_model_settings(
    global: &ModelDefaults,
    project: Option<&ModelDefaults>,
    roles: &[(kas_domain::RoleName, ModelChoice)],
    resolved: &[(kas_domain::RoleName, ModelChoice)],
) -> String {
    let mut lines = vec![
        format!("global {}", format_model_defaults(global)),
        match project {
            Some(defaults) => format!("project {}", format_model_defaults(defaults)),
            None => "project (none — using global)".into(),
        },
    ];
    if roles.is_empty() {
        lines.push("roles (none)".into());
    } else {
        for (role, choice) in roles {
            lines.push(format!("role {} {}", role, format_model_choice(choice)));
        }
    }
    for (role, choice) in resolved {
        lines.push(format!("resolved {} {}", role, format_model_choice(choice)));
    }
    lines.join("\n")
}

/// Formats a model choice.
#[must_use]
pub(crate) fn format_model_choice(choice: &ModelChoice) -> String {
    match &choice.reasoning_effort {
        Some(effort) => format!(
            "provider={} model={} effort={}",
            choice.provider, choice.model, effort
        ),
        None => format!("provider={} model={}", choice.provider, choice.model),
    }
}

fn format_model_defaults(defaults: &ModelDefaults) -> String {
    format!(
        "coordinator=({}) worker=({})",
        format_model_choice(&defaults.coordinator),
        format_model_choice(&defaults.worker)
    )
}

fn format_agent_event_kind(kind: &AgentEventKind) -> String {
    match kind {
        AgentEventKind::Started => "started".into(),
        AgentEventKind::UserMessage { text } => format!("user {}", truncate(text, 80)),
        AgentEventKind::AssistantText { text } => format!("assistant {}", truncate(text, 80)),
        AgentEventKind::Thought { text } => format!("thought {}", truncate(text, 80)),
        AgentEventKind::ToolCall {
            call_id,
            title,
            tool_kind,
        } => format!(
            "tool_call {call_id} {} {title}",
            format_tool_kind(*tool_kind)
        ),
        AgentEventKind::ToolResult {
            call_id,
            status,
            output,
        } => format!(
            "tool_result {call_id} {} {}",
            format_tool_status(*status),
            output
                .as_deref()
                .map_or_else(|| "-".into(), |text| truncate(text, 60))
        ),
        AgentEventKind::Plan { entries } => format!("plan entries={}", entries.len()),
        AgentEventKind::PermissionRequested { request_id } => {
            format!("permission_requested {request_id}")
        }
        AgentEventKind::Usage { usage } => format!("usage {}", format_tokens(*usage)),
        AgentEventKind::TurnFinished { stop_reason } => {
            format!("turn_finished {}", format_stop_reason(*stop_reason))
        }
        AgentEventKind::Error { message } => format!("error {}", truncate(message, 80)),
        AgentEventKind::LimitHit {
            kind, resets_at, ..
        } => match resets_at {
            Some(at) => match at.format(&time::format_description::well_known::Rfc3339) {
                Ok(instant) => format!("limit hit {} · resets {instant}", kind.name()),
                Err(_) => format!("limit hit {} · reset unknown", kind.name()),
            },
            None => format!("limit hit {} · reset unknown", kind.name()),
        },
        AgentEventKind::Exited { exit_code } => match exit_code {
            Some(code) => format!("exited {code}"),
            None => "exited".into(),
        },
    }
}

fn format_tool_kind(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::Read => "read",
        ToolKind::Edit => "edit",
        ToolKind::Delete => "delete",
        ToolKind::Move => "move",
        ToolKind::Search => "search",
        ToolKind::Execute => "execute",
        ToolKind::Think => "think",
        ToolKind::Fetch => "fetch",
        ToolKind::Other => "other",
    }
}

fn format_tool_status(status: ToolCallStatus) -> &'static str {
    match status {
        ToolCallStatus::Pending => "pending",
        ToolCallStatus::InProgress => "in_progress",
        ToolCallStatus::Completed => "completed",
        ToolCallStatus::Failed => "failed",
    }
}

fn format_stop_reason(reason: StopReason) -> &'static str {
    match reason {
        StopReason::EndTurn => "end_turn",
        StopReason::MaxTokens => "max_tokens",
        StopReason::MaxTurnRequests => "max_turn_requests",
        StopReason::Refusal => "refusal",
        StopReason::Cancelled => "cancelled",
    }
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

fn format_task_status(status: &TaskStatus) -> String {
    match status {
        TaskStatus::Todo => "todo".into(),
        TaskStatus::InProgress => "in_progress".into(),
        TaskStatus::Review => "review".into(),
        TaskStatus::Done => "done".into(),
        TaskStatus::Blocked { .. } => "blocked".into(),
    }
}

fn format_message_kind(kind: MessageKind) -> &'static str {
    match kind {
        MessageKind::Question => "question",
        MessageKind::Answer => "answer",
        MessageKind::Handoff => "handoff",
        MessageKind::ContractChanged => "contract_changed",
        MessageKind::Note => "note",
    }
}

fn format_sender(sender: &Sender) -> String {
    match sender {
        Sender::Agent { id } => format!("agent:{id}"),
        Sender::User => "user".into(),
        Sender::System => "system".into(),
    }
}

fn format_tokens(usage: TokenUsage) -> String {
    format!("{}", usage.total())
}

fn truncate(text: &str, max_chars: usize) -> String {
    let mut out: String = text.chars().take(max_chars).collect();
    if text.chars().count() > max_chars {
        out.push('…');
    }
    out
}

/// Short status line for `run_command` / `command_status`.
#[must_use]
pub(crate) fn format_command_status_line(run: &CommandRun) -> String {
    match run.status() {
        CommandStatus::Queued { position, reason } => match reason {
            QueueReason::HeavyCap { running, cap } => {
                format!("queued #{position}: {running} of {cap} heavy running")
            }
            QueueReason::Memory { used_percent } => {
                format!("queued #{position}: RAM {used_percent} %")
            }
            QueueReason::Load { load_percent } => {
                format!("queued #{position}: CPU {load_percent} %")
            }
        },
        CommandStatus::Running { .. } => "running".into(),
        CommandStatus::Exited { code } => format!("exited {code}"),
        CommandStatus::Failed { message } => format!("failed: {}", truncate(message, 80)),
        CommandStatus::Killed { reason, .. } => format!("killed: {}", truncate(reason, 80)),
        CommandStatus::Cancelled { .. } => "cancelled".into(),
    }
}

/// One-line command run summary for `list_commands`.
#[must_use]
pub(crate) fn format_command_run(run: &CommandRun) -> String {
    let argv = run.argv().join(" ");
    let agent = run.agent().map_or_else(|| "-".into(), |id| id.to_string());
    format!(
        "id={} agent={} class={:?} {} argv={}",
        run.id(),
        agent,
        run.class(),
        format_command_status_line(run),
        truncate(&argv, 80)
    )
}

/// Multi-line system load snapshot for `get_system_load`.
#[must_use]
pub(crate) fn format_system_load(
    load: &SystemLoad,
    running_heavy: u32,
    limits: &CommandLimits,
    queued: u32,
) -> String {
    format!(
        "ram={}% available={} cpu={}% heavy={}/{} queued={}",
        load.ram_used_percent,
        load.ram_available_bytes,
        load.cpu_percent,
        running_heavy,
        limits.heavy_cap,
        queued
    )
}

/// Progress fragment for `command_status`.
#[must_use]
pub(crate) fn format_command_progress(progress: &CommandProgress) -> String {
    match progress {
        CommandProgress::Tests {
            passed,
            failed,
            skipped,
            total,
        } => match total {
            Some(total) => format!("tests {passed}/{failed}/{skipped} of {total}"),
            None => format!("tests {passed}/{failed}/{skipped}"),
        },
        CommandProgress::Build { done, total } => match total {
            Some(total) => format!("build {done}/{total}"),
            None => format!("build {done}"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kas_domain::LimitKind;

    #[test]
    fn formats_limit_hit_with_reset_time() {
        let resets_at = time::Date::from_calendar_date(2026, time::Month::March, 18)
            .expect("date")
            .with_hms(15, 0, 0)
            .expect("time")
            .assume_offset(time::UtcOffset::from_hms(1, 0, 0).expect("offset"));
        let kind = AgentEventKind::LimitHit {
            kind: LimitKind::Window5h,
            resets_at: Some(resets_at),
            message: "5-hour limit reached".into(),
        };
        assert_eq!(
            format_agent_event_kind(&kind),
            "limit hit window_5h · resets 2026-03-18T15:00:00+01:00"
        );
    }

    #[test]
    fn formats_limit_hit_unknown_reset() {
        let kind = AgentEventKind::LimitHit {
            kind: LimitKind::Unknown,
            resets_at: None,
            message: "usage limit".into(),
        };
        assert_eq!(
            format_agent_event_kind(&kind),
            "limit hit unknown · reset unknown"
        );
    }

    #[test]
    fn waiting_limit_status_resumes_when_reset_known() {
        let resets_at = OffsetDateTime::UNIX_EPOCH + time::Duration::hours(15);
        assert_eq!(
            format_waiting_limit(Some(resets_at), None, UtcOffset::UTC),
            "waiting for limit · resumes 15:00"
        );
    }

    #[test]
    fn waiting_limit_status_checking_again_when_reset_unknown() {
        let next_check =
            OffsetDateTime::UNIX_EPOCH + time::Duration::hours(14) + time::Duration::minutes(20);
        assert_eq!(
            format_waiting_limit(None, Some(next_check), UtcOffset::UTC),
            "waiting for limit · checking again 14:20"
        );
    }
}
