//! [`TimelineService`] read model for one task.

use super::events::{TimeWindow, entries_from_events, load_events};
use super::sources::{
    checkpoint_entries, command_entries, load_messages, message_entries, review_entries,
};
use super::types::{TaskTimeline, TimelineEntry};
use crate::services::CommandService;
use crate::services::lookup::not_found;
use crate::{AppError, AppResult, Deps};
use kas_domain::{Agent, Task, TaskId};
use std::sync::Arc;
use time::OffsetDateTime;

/// Cap on timeline entries returned to the UI.
const ENTRY_CAP: usize = 5000;

/// Assembles one task's timeline from stored data.
pub struct TimelineService {
    deps: Deps,
    commands: Arc<CommandService>,
}

impl TimelineService {
    /// Builds a read service over shared deps and the command queue.
    #[must_use]
    pub fn new(deps: Deps, commands: Arc<CommandService>) -> Arc<Self> {
        Arc::new(Self { deps, commands })
    }

    /// Timeline of `task`, or an empty timeline when the task never started.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the task or its assignee is missing, [`AppError::Validation`]
    /// when the assignee belongs to another project, or storage / runtime failures.
    pub async fn task_timeline(&self, task_id: TaskId) -> AppResult<TaskTimeline> {
        let task = not_found(
            "task",
            task_id.to_string(),
            self.deps.tasks.get(task_id).await?,
        )?;
        let Some(started) = task.started_at() else {
            return Ok(empty_timeline(task_id));
        };
        let now = self.deps.clock.now();
        let window = TimeWindow {
            start: started,
            end: task.finished_at().unwrap_or(now),
        };
        let assignee = self.load_assignee(&task).await?;
        let mut entries = self
            .collect_entries(&task, assignee.as_ref(), window)
            .await?;
        entries.sort_by_key(|entry| entry.at);
        let truncated = entries.len() > ENTRY_CAP;
        entries.truncate(ENTRY_CAP);
        Ok(TaskTimeline {
            task: task_id,
            from: Some(entries.first().map_or(started, |entry| entry.at)),
            to: timeline_to(&entries, task.finished_at(), now),
            entries,
            truncated,
        })
    }

    async fn load_assignee(&self, task: &Task) -> AppResult<Option<Agent>> {
        let Some(agent_id) = task.assignee() else {
            return Ok(None);
        };
        let agent = not_found(
            "agent",
            agent_id.to_string(),
            self.deps.agents.get(agent_id).await?,
        )?;
        if agent.project_id() != task.project_id() {
            return Err(AppError::Validation(
                "assignee belongs to another project".into(),
            ));
        }
        Ok(Some(agent))
    }

    async fn collect_entries(
        &self,
        task: &Task,
        assignee: Option<&Agent>,
        window: TimeWindow,
    ) -> AppResult<Vec<TimelineEntry>> {
        let mut entries = Vec::new();
        let messages = if assignee.is_some() {
            load_messages(&self.deps, task.project_id()).await?
        } else {
            Vec::new()
        };
        if let Some(agent) = assignee {
            let events = load_events(self.deps.event_log.as_ref(), agent.id()).await?;
            entries.extend(entries_from_events(agent.id(), &events, window));
            entries.extend(command_entries(
                &self.commands,
                task.project_id(),
                agent.id(),
                window,
            ));
            entries.extend(message_entries(&messages, task.project_id(), agent, window));
            entries.extend(checkpoint_entries(&self.deps, task, window).await?);
        }
        entries.extend(review_entries(task, assignee, &messages, window));
        Ok(entries)
    }
}

fn empty_timeline(task: TaskId) -> TaskTimeline {
    TaskTimeline {
        task,
        from: None,
        to: None,
        entries: Vec::new(),
        truncated: false,
    }
}

fn timeline_to(
    entries: &[TimelineEntry],
    finished_at: Option<OffsetDateTime>,
    now: OffsetDateTime,
) -> Option<OffsetDateTime> {
    if entries.is_empty() {
        return None;
    }
    if finished_at.is_none() {
        return Some(now);
    }
    entries.last().map(|entry| entry.until.unwrap_or(entry.at))
}
