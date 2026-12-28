//! One-line summaries for tasks, messages, permissions and projects.

use super::format_sender;
use kas_app::{MESSAGE_REPLY_CAP, subject_repeats_body};
use kas_domain::{Message, MessageKind, PermissionRequest, Project, Task, TaskStatus};
use std::fmt::Write as _;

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

/// Characters of a body shown in the project timeline.
const TIMELINE_BODY_CHARS: usize = 120;

/// One-line timeline entry: a short body, with the call that returns the rest.
#[must_use]
pub(crate) fn format_message(message: &Message) -> String {
    let mut body = truncate(message.body(), TIMELINE_BODY_CHARS);
    if body.len() != message.body().len() {
        let _ = write!(body, " (full text: list_messages id={})", message.id());
    }
    message_line(message, &body)
}

/// A message with its whole body.
#[must_use]
pub(crate) fn format_message_full(message: &Message) -> String {
    message_line(message, message.body())
}

/// Whole messages from the start of `messages`, up to [`MESSAGE_REPLY_CAP`] bytes and at
/// least one; says how many are left and how to get them.
#[must_use]
pub(crate) fn format_message_page(messages: &[Message]) -> String {
    let mut text = String::new();
    let mut last = None;
    for (index, message) in messages.iter().enumerate() {
        let entry = format_message_full(message);
        if let Some(after) = last
            && text.len() + entry.len() > MESSAGE_REPLY_CAP
        {
            let left = messages.len() - index;
            let _ = write!(
                text,
                "\n{left} more message(s) not shown: read_inbox after={after} (same unread_only) for the next ones"
            );
            break;
        }
        if last.is_some() {
            text.push('\n');
        }
        text.push_str(&entry);
        last = Some(message.id());
    }
    text
}

fn message_line(message: &Message, body: &str) -> String {
    let subject = if subject_repeats_body(message) {
        String::new()
    } else {
        format!("subject={} ", message.subject())
    };
    format!(
        "id={} kind={} from={} {subject}body={body}",
        message.id(),
        format_message_kind(message.kind()),
        format_sender(message.from()),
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

pub(super) fn format_task_status(status: &TaskStatus) -> String {
    match status {
        TaskStatus::Todo => "todo".into(),
        TaskStatus::InProgress => "in_progress".into(),
        TaskStatus::Review => "review".into(),
        TaskStatus::Done => "done".into(),
        TaskStatus::Blocked { .. } => "blocked".into(),
        TaskStatus::Cancelled => "cancelled".into(),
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

pub(crate) fn truncate(text: &str, max_chars: usize) -> String {
    let mut out: String = text.chars().take(max_chars).collect();
    if text.chars().count() > max_chars {
        out.push('…');
    }
    out
}
