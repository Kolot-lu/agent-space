//! Short text formatting for MCP tool results.

use kas_app::AppError;
use kas_domain::{
    Agent, AgentKind, AgentStatus, Message, MessageKind, PermissionRequest, Project, Sender, Task,
    TaskStatus, TokenUsage,
};
use rmcp::{ErrorData as McpError, model::CallToolResult, model::ContentBlock};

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

/// One-line agent summary.
#[must_use]
pub(crate) fn format_agent(agent: &Agent) -> String {
    format!(
        "{} id={} status={} role={} kind={} tokens={}",
        agent.name(),
        agent.id(),
        format_agent_status(agent.status()),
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

fn format_agent_status(status: &AgentStatus) -> String {
    match status {
        AgentStatus::Created => "created".into(),
        AgentStatus::Starting => "starting".into(),
        AgentStatus::Idle => "idle".into(),
        AgentStatus::Running => "running".into(),
        AgentStatus::Pausing => "pausing".into(),
        AgentStatus::Paused => "paused".into(),
        AgentStatus::WaitingPermission => "waiting_permission".into(),
        AgentStatus::WaitingLimit { .. } => "waiting_limit".into(),
        AgentStatus::Stopped => "stopped".into(),
        AgentStatus::Failed { .. } => "failed".into(),
    }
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
