//! Command, message, checkpoint and review entries for a task timeline.

use super::events::TimeWindow;
use super::title::{clip_title, first_line_title};
use super::types::{TimelineEntry, TimelineLane, TimelineRef};
use crate::services::review::parse_send_back_body;
use crate::services::{CommandFilter, CommandService};
use crate::{AppResult, Checkpoint, Deps};
use kas_domain::{Agent, AgentId, Message, ProjectId, Recipient, Sender, Task};
use time::OffsetDateTime;

const MESSAGE_LIMIT: usize = 100_000;

/// Command-run entries of `agent` inside `window`.
#[must_use]
pub(super) fn command_entries(
    commands: &CommandService,
    project: ProjectId,
    agent: AgentId,
    window: TimeWindow,
) -> Vec<TimelineEntry> {
    commands
        .list(CommandFilter {
            project: Some(project),
            agent: Some(agent),
            include_finished: true,
        })
        .into_iter()
        .filter(|run| run.project() == project && run.agent() == Some(agent))
        .filter_map(|run| {
            let at = run.started_at().unwrap_or_else(|| run.queued_at());
            window.contains(at).then(|| TimelineEntry {
                at,
                until: run.finished_at(),
                lane: TimelineLane::Command,
                title: clip_title(&run.argv().join(" ")),
                target: TimelineRef::Command { command: run.id() },
            })
        })
        .collect()
}

/// Mailbox messages sent or received by `agent` inside `window`.
#[must_use]
pub(super) fn message_entries(
    messages: &[Message],
    project: ProjectId,
    agent: &Agent,
    window: TimeWindow,
) -> Vec<TimelineEntry> {
    messages
        .iter()
        .filter(|message| message.project_id() == project)
        .filter(|message| involves(message, agent))
        .filter(|message| window.contains(message.created_at()))
        .map(|message| TimelineEntry {
            at: message.created_at(),
            until: None,
            lane: TimelineLane::Message,
            title: message_title(message),
            target: TimelineRef::Message {
                message: message.id(),
            },
        })
        .collect()
}

/// Project mailbox snapshot used by message and review lanes.
pub(super) async fn load_messages(deps: &Deps, project: ProjectId) -> AppResult<Vec<Message>> {
    deps.messages.list_by_project(project, MESSAGE_LIMIT).await
}

/// Checkpoint entries for `task` inside `window`.
pub(super) async fn checkpoint_entries(
    deps: &Deps,
    task: &Task,
    window: TimeWindow,
) -> AppResult<Vec<TimelineEntry>> {
    let items = load_checkpoints(deps, task).await?;
    Ok(items
        .into_iter()
        .filter_map(|item| checkpoint_entry(&item, window))
        .collect())
}

/// Review entries from stored timestamps: send-back notes and `finished_at`.
#[must_use]
pub(super) fn review_entries(
    task: &Task,
    agent: Option<&Agent>,
    messages: &[Message],
    window: TimeWindow,
) -> Vec<TimelineEntry> {
    let mut entries = Vec::new();
    if let Some(agent) = agent {
        for message in messages {
            if let Some(entry) = send_back_entry(task, agent, message, window) {
                entries.push(entry);
            }
        }
    }
    if let Some(at) = task.finished_at()
        && window.contains(at)
    {
        entries.push(TimelineEntry {
            at,
            until: None,
            lane: TimelineLane::Review,
            title: clip_title("Done"),
            target: TimelineRef::Status,
        });
    }
    entries
}

async fn load_checkpoints(deps: &Deps, task: &Task) -> AppResult<Vec<Checkpoint>> {
    match crate::services::agent_worktree::resolve_agent_worktree(deps, task).await? {
        crate::services::agent_worktree::WorktreeResolution::Worktree(paths) => {
            let list = deps
                .workspace
                .list_checkpoints(&paths.worktree, &task.id().to_string())
                .await?;
            Ok(list.items)
        }
        crate::services::agent_worktree::WorktreeResolution::NoAssignee
        | crate::services::agent_worktree::WorktreeResolution::InPlace { .. } => Ok(Vec::new()),
    }
}

fn checkpoint_entry(item: &Checkpoint, window: TimeWindow) -> Option<TimelineEntry> {
    let at = OffsetDateTime::from_unix_timestamp(item.created_at).ok()?;
    window.contains(at).then(|| TimelineEntry {
        at,
        until: None,
        lane: TimelineLane::Checkpoint,
        title: clip_title(&item.label),
        target: TimelineRef::Checkpoint {
            checkpoint: item.number,
        },
    })
}

fn send_back_entry(
    task: &Task,
    agent: &Agent,
    message: &Message,
    window: TimeWindow,
) -> Option<TimelineEntry> {
    if message.project_id() != task.project_id() || !window.contains(message.created_at()) {
        return None;
    }
    if !matches!(message.to(), Recipient::Agent { id } if *id == agent.id()) {
        return None;
    }
    let (title, _) = parse_send_back_body(message.body())?;
    if title != task.title().as_str() {
        return None;
    }
    Some(TimelineEntry {
        at: message.created_at(),
        until: None,
        lane: TimelineLane::Review,
        title: clip_title("Sent back"),
        target: TimelineRef::Status,
    })
}

fn involves(message: &Message, agent: &Agent) -> bool {
    let id = agent.id();
    matches!(message.from(), Sender::Agent { id: from } if *from == id)
        || matches!(message.to(), Recipient::Agent { id: to } if *to == id)
        || matches!(message.to(), Recipient::Broadcast)
        || matches!(message.to(), Recipient::Role { name } if name == agent.role())
}

fn message_title(message: &Message) -> String {
    if message.subject().trim().is_empty() {
        first_line_title(message.body())
    } else {
        clip_title(message.subject())
    }
}
