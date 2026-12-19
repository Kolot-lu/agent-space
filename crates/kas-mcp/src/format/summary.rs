//! One-line summaries for tasks, messages, permissions and projects.

use kas_domain::{Message, MessageKind, PermissionRequest, Project, Sender, Task, TaskStatus};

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

pub(crate) fn truncate(text: &str, max_chars: usize) -> String {
    let mut out: String = text.chars().take(max_chars).collect();
    if text.chars().count() > max_chars {
        out.push('…');
    }
    out
}
