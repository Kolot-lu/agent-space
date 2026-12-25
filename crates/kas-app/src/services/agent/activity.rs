//! Read model: what one agent is doing right now.

use super::AgentService;
use crate::services::commands::{CommandFilter, CommandService};
use crate::{AppResult, ProjectScope};
use kas_domain::{
    Agent, AgentEvent, AgentEventKind, AgentId, AgentStatus, CommandRun, PermissionRequestId, Task,
    TaskId, TaskStatus, ToolCallStatus,
};
use time::OffsetDateTime;

const EVENT_TAIL: usize = 200;
const LAST_TOOLS: usize = 5;

/// One recent tool call on the current turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityToolCall {
    title: String,
    status: ToolCallStatus,
}

impl ActivityToolCall {
    /// Tool title as reported by the provider.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Latest known status of the call.
    #[must_use]
    pub fn status(&self) -> ToolCallStatus {
        self.status
    }
}

/// Assigned task shown on the activity snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityTask {
    id: TaskId,
    title: String,
    status: TaskStatus,
}

impl ActivityTask {
    /// Task id.
    #[must_use]
    pub fn id(&self) -> TaskId {
        self.id
    }

    /// Task title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Current task status.
    #[must_use]
    pub fn status(&self) -> &TaskStatus {
        &self.status
    }
}

/// One unfinished command owned by the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityCommand {
    run: CommandRun,
    elapsed_secs: i64,
}

impl ActivityCommand {
    /// Command snapshot.
    #[must_use]
    pub fn run(&self) -> &CommandRun {
        &self.run
    }

    /// Seconds since the process started, or since queue time when still queued.
    #[must_use]
    pub fn elapsed_secs(&self) -> i64 {
        self.elapsed_secs
    }
}

/// Coordinator snapshot of one agent's current work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentActivity {
    agent: Agent,
    unread: usize,
    permission_id: Option<PermissionRequestId>,
    next_check_at: Option<OffsetDateTime>,
    task: Option<ActivityTask>,
    turn_started_at: Option<OffsetDateTime>,
    tool_calls: Vec<ActivityToolCall>,
    commands: Vec<ActivityCommand>,
}

impl AgentActivity {
    /// Agent row.
    #[must_use]
    pub fn agent(&self) -> &Agent {
        &self.agent
    }

    /// Unread mailbox messages.
    #[must_use]
    pub fn unread(&self) -> usize {
        self.unread
    }

    /// Oldest pending permission request, if any.
    #[must_use]
    pub fn permission_id(&self) -> Option<PermissionRequestId> {
        self.permission_id
    }

    /// Next limit probe time, when a timer is stored.
    #[must_use]
    pub fn next_check_at(&self) -> Option<OffsetDateTime> {
        self.next_check_at
    }

    /// Current assigned task, if any.
    #[must_use]
    pub fn task(&self) -> Option<&ActivityTask> {
        self.task.as_ref()
    }

    /// Start of the current turn, if one is open.
    #[must_use]
    pub fn turn_started_at(&self) -> Option<OffsetDateTime> {
        self.turn_started_at
    }

    /// Last tool calls of the current turn (at most five).
    #[must_use]
    pub fn tool_calls(&self) -> &[ActivityToolCall] {
        &self.tool_calls
    }

    /// Unfinished commands of this agent.
    #[must_use]
    pub fn commands(&self) -> &[ActivityCommand] {
        &self.commands
    }
}

impl AgentService {
    /// Builds a snapshot of `id`: status waits, current task, turn, tools and commands.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when the agent is missing, or storage failures.
    pub async fn activity(
        &self,
        scope: ProjectScope,
        id: AgentId,
        commands: &CommandService,
    ) -> AppResult<AgentActivity> {
        let agent = self.get(scope, id).await?;
        let unread = self.deps.messages.inbox(id, true).await?.len();
        let permission_id = self
            .deps
            .permissions
            .list_pending(&[id])
            .await?
            .into_iter()
            .next()
            .map(|request| request.id());
        let next_check_at = next_limit_check(&self.deps, agent.status()).await?;
        let task = current_task(&self.deps, &agent).await?;
        let events = tail_events(&self.deps, id).await?;
        let turn = turn_events(&events);
        let turn_started_at = turn.first().map(|event| event.at);
        let tool_calls = last_tool_calls(turn);
        let now = self.deps.clock.now();
        let commands = agent_commands(commands, &agent, now);
        Ok(AgentActivity {
            agent,
            unread,
            permission_id,
            next_check_at,
            task,
            turn_started_at,
            tool_calls,
            commands,
        })
    }
}

async fn next_limit_check(
    deps: &crate::Deps,
    status: &AgentStatus,
) -> AppResult<Option<OffsetDateTime>> {
    let AgentStatus::WaitingLimit { provider, .. } = status else {
        return Ok(None);
    };
    Ok(deps
        .limit_timers
        .get(provider)
        .await?
        .map(|state| state.next_check_at))
}

async fn current_task(deps: &crate::Deps, agent: &Agent) -> AppResult<Option<ActivityTask>> {
    let tasks = deps.tasks.list_by_project(agent.project_id()).await?;
    Ok(pick_task(&tasks, agent.id()).map(|task| ActivityTask {
        id: task.id(),
        title: task.title().as_str().to_owned(),
        status: task.status().clone(),
    }))
}

fn pick_task(tasks: &[Task], agent: AgentId) -> Option<&Task> {
    let assigned: Vec<&Task> = tasks
        .iter()
        .filter(|task| task.assignee() == Some(agent))
        .collect();
    assigned
        .iter()
        .copied()
        .find(|task| matches!(task.status(), TaskStatus::InProgress))
        .or_else(|| {
            assigned
                .into_iter()
                .find(|task| !matches!(task.status(), TaskStatus::Done))
        })
}

async fn tail_events(deps: &crate::Deps, id: AgentId) -> AppResult<Vec<AgentEvent>> {
    let Some(last) = deps.event_log.last_seq(id).await? else {
        return Ok(Vec::new());
    };
    let after = last.saturating_sub(EVENT_TAIL as u64);
    deps.event_log.tail(id, after, EVENT_TAIL).await
}

fn turn_events(events: &[AgentEvent]) -> &[AgentEvent] {
    let start = events
        .iter()
        .rposition(|event| matches!(event.kind, AgentEventKind::TurnFinished { .. }))
        .map_or(0, |index| index + 1);
    &events[start..]
}

fn last_tool_calls(events: &[AgentEvent]) -> Vec<ActivityToolCall> {
    let mut calls: Vec<(String, String, ToolCallStatus)> = Vec::new();
    for event in events {
        match &event.kind {
            AgentEventKind::ToolCall { call_id, title, .. } => {
                // A later event for the same call refreshes its title, not its position.
                if let Some(row) = calls.iter_mut().find(|(id, _, _)| id == call_id) {
                    row.1.clone_from(title);
                } else {
                    calls.push((call_id.clone(), title.clone(), ToolCallStatus::Pending));
                }
            }
            AgentEventKind::ToolResult {
                call_id, status, ..
            } => {
                if let Some(row) = calls.iter_mut().rev().find(|(id, _, _)| id == call_id) {
                    row.2 = *status;
                }
            }
            _ => {}
        }
    }
    let skip = calls.len().saturating_sub(LAST_TOOLS);
    calls
        .into_iter()
        .skip(skip)
        .map(|(_, title, status)| ActivityToolCall { title, status })
        .collect()
}

fn agent_commands(
    commands: &CommandService,
    agent: &Agent,
    now: OffsetDateTime,
) -> Vec<ActivityCommand> {
    commands
        .list(CommandFilter {
            project: Some(agent.project_id()),
            agent: Some(agent.id()),
            include_finished: false,
        })
        .into_iter()
        .map(|run| {
            let start = run.started_at().unwrap_or_else(|| run.queued_at());
            ActivityCommand {
                elapsed_secs: (now - start).whole_seconds().max(0),
                run,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kas_domain::ToolKind;

    fn event(seq: u64, kind: AgentEventKind) -> AgentEvent {
        AgentEvent {
            agent_id: AgentId::from_uuid(uuid::Uuid::nil()),
            seq,
            at: OffsetDateTime::UNIX_EPOCH,
            kind,
        }
    }

    fn call(seq: u64, id: &str, title: &str) -> AgentEvent {
        event(
            seq,
            AgentEventKind::ToolCall {
                call_id: id.into(),
                title: title.into(),
                tool_kind: ToolKind::Execute,
                description: None,
                added: None,
                removed: None,
            },
        )
    }

    #[test]
    fn repeated_tool_call_events_update_one_row() {
        let events = [
            call(1, "c1", "Terminal"),
            call(2, "c1", "ls -la"),
            call(3, "c2", "pwd"),
            event(
                4,
                AgentEventKind::ToolResult {
                    call_id: "c1".into(),
                    status: ToolCallStatus::Completed,
                    output: None,
                },
            ),
        ];
        let calls = last_tool_calls(&events);
        let rows: Vec<_> = calls.iter().map(|c| (c.title(), c.status())).collect();
        assert_eq!(
            rows,
            vec![
                ("ls -la", ToolCallStatus::Completed),
                ("pwd", ToolCallStatus::Pending)
            ]
        );
    }
}
