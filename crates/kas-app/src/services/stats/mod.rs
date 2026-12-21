//! Model stats read model: attribution of Done tasks, then pure aggregation.

mod active;
mod attribution;

use crate::SettingsService;
use crate::ports::{TaskModelTokens, UsageFilter, UsageRepo};
use crate::services::lookup::{load_project, role_is_coordinator};
use crate::services::usage::{agent_events, scoped_project};
use crate::{AppResult, Deps, ProjectScope};
use attribution::{in_window, sample_of};
use kas_domain::{
    Agent, AgentEvent, AgentId, Message, ModelStats, ProjectId, ProviderId, RoleName, StatsWindow,
    Task, TaskId, TaskStatus, aggregate,
};
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{Arc, Mutex, Weak};
use time::{OffsetDateTime, UtcOffset};

const MAILBOX_LIMIT: usize = 100_000;

/// Builds per-role model stats from finished tasks and the usage ledger.
pub struct StatsService {
    deps: Deps,
    repo: Arc<dyn UsageRepo>,
    offset: UtcOffset,
    settings: Mutex<Option<Weak<SettingsService>>>,
}

impl StatsService {
    /// Builds a service over shared deps and the usage ledger.
    #[must_use]
    pub fn new(deps: Deps, usage_repo: Arc<dyn UsageRepo>) -> Arc<Self> {
        let offset = UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC);
        Arc::new(Self {
            deps,
            repo: usage_repo,
            offset,
            settings: Mutex::new(None),
        })
    }

    /// Binds settings used to resolve each role's current model.
    pub fn bind_settings(&self, settings: &Arc<SettingsService>) {
        *crate::services::lock(&self.settings) = Some(Arc::downgrade(settings));
    }

    /// Stats for Done tasks whose `finished_at` falls in `window`.
    ///
    /// `project: None` is every project and is Owner-only; a token scope must pass its project.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when the scope cannot see `project`, or storage failures.
    pub async fn model_stats(
        &self,
        scope: ProjectScope,
        project: Option<ProjectId>,
        window: StatsWindow,
    ) -> AppResult<ModelStats> {
        let project = scoped_project(scope, project)?;
        if let Some(id) = project {
            load_project(&self.deps, id).await?;
        }
        let since = window.start(self.deps.clock.now(), self.offset);
        let totals = self
            .repo
            .task_model_totals(self.ledger_filter(project))
            .await?;
        let grouped = group_totals(totals);
        let projects = self.projects_in_scope(project).await?;
        let mut samples = Vec::new();
        let mut unattributed = 0_u32;
        let mut events: HashMap<AgentId, Vec<AgentEvent>> = HashMap::new();
        for id in &projects {
            self.collect_project(
                *id,
                since,
                &grouped,
                &mut events,
                &mut samples,
                &mut unattributed,
            )
            .await?;
        }
        let agents = match project {
            Some(id) => self.deps.agents.list_by_project(id).await?,
            None => Vec::new(),
        };
        let mut stats = aggregate(&samples, &|role| self.current_model(project, role, &agents));
        stats.unattributed = unattributed;
        Ok(stats)
    }

    fn ledger_filter(&self, project: Option<ProjectId>) -> UsageFilter {
        UsageFilter {
            project,
            since: OffsetDateTime::UNIX_EPOCH,
            task: None,
            role: None,
            offset: self.offset,
        }
    }

    async fn projects_in_scope(&self, project: Option<ProjectId>) -> AppResult<Vec<ProjectId>> {
        if let Some(id) = project {
            return Ok(vec![id]);
        }
        Ok(self
            .deps
            .projects
            .list()
            .await?
            .into_iter()
            .map(|row| row.id())
            .collect())
    }

    async fn collect_project(
        &self,
        project: ProjectId,
        since: OffsetDateTime,
        grouped: &HashMap<TaskId, Vec<TaskModelTokens>>,
        events: &mut HashMap<AgentId, Vec<AgentEvent>>,
        samples: &mut Vec<kas_domain::TaskSample>,
        unattributed: &mut u32,
    ) -> AppResult<()> {
        let tasks = self.deps.tasks.list_by_project(project).await?;
        let messages = self
            .deps
            .messages
            .list_by_project(project, MAILBOX_LIMIT)
            .await?;
        let mut sink = CollectSink {
            grouped,
            events,
            samples,
            unattributed,
        };
        for task in tasks {
            self.collect_task(&task, since, &messages, &mut sink)
                .await?;
        }
        Ok(())
    }

    async fn collect_task(
        &self,
        task: &Task,
        since: OffsetDateTime,
        messages: &[Message],
        sink: &mut CollectSink<'_>,
    ) -> AppResult<()> {
        if !matches!(task.status(), TaskStatus::Done) || !in_window(task.finished_at(), since) {
            return Ok(());
        }
        let empty: &[TaskModelTokens] = &[];
        let rows = sink.grouped.get(&task.id()).map_or(empty, Vec::as_slice);
        if rows.is_empty() {
            *sink.unattributed = sink.unattributed.saturating_add(1);
            return Ok(());
        }
        let agent_events = self.events_of(task, sink.events).await?;
        if let Some(sample) = sample_of(task, rows, messages, agent_events) {
            sink.samples.push(sample);
        } else {
            *sink.unattributed = sink.unattributed.saturating_add(1);
        }
        Ok(())
    }

    async fn events_of<'a>(
        &self,
        task: &Task,
        cache: &'a mut HashMap<AgentId, Vec<AgentEvent>>,
    ) -> AppResult<&'a [AgentEvent]> {
        let Some(agent) = task.assignee() else {
            return Ok(&[]);
        };
        if let Entry::Vacant(slot) = cache.entry(agent) {
            slot.insert(agent_events(&self.deps, agent).await?);
        }
        Ok(cache.get(&agent).map_or(&[], Vec::as_slice))
    }

    fn current_model(
        &self,
        project: Option<ProjectId>,
        role: &RoleName,
        agents: &[Agent],
    ) -> Option<(ProviderId, String)> {
        let project = project?;
        let settings = crate::services::lock(&self.settings)
            .as_ref()
            .and_then(Weak::upgrade)?;
        let choice = settings.resolve(role_is_coordinator(agents, role), project, role, None);
        Some((choice.provider, choice.model.as_str().to_owned()))
    }
}

struct CollectSink<'a> {
    grouped: &'a HashMap<TaskId, Vec<TaskModelTokens>>,
    events: &'a mut HashMap<AgentId, Vec<AgentEvent>>,
    samples: &'a mut Vec<kas_domain::TaskSample>,
    unattributed: &'a mut u32,
}

fn group_totals(rows: Vec<TaskModelTokens>) -> HashMap<TaskId, Vec<TaskModelTokens>> {
    let mut map: HashMap<TaskId, Vec<TaskModelTokens>> = HashMap::new();
    for row in rows {
        map.entry(row.task).or_default().push(row);
    }
    map
}
