//! Token usage ledger, summaries and standing budgets.

mod backfill;
mod budgets;
mod check;
mod hint;
mod scan;
mod summary;

pub(crate) use scan::agent_events;
pub use scan::event_tokens;
pub(crate) use summary::scoped_project;

use crate::ports::{FeedRepo, OutputBytes, OutputBytesRepo, UsageRepo};
use crate::services::AgentService;
use crate::{AppResult, Deps};
use kas_domain::{Agent, BudgetPeriod, BudgetScope, DailyTokens, ProjectId, TokenUsage, UsageRow};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use time::{Duration, OffsetDateTime, UtcOffset};

const CHECK_THROTTLE: Duration = Duration::seconds(30);
const CHANGED_THROTTLE: Duration = Duration::seconds(5);

/// Input for creating or replacing a standing budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetInput {
    /// Existing id when replacing; `None` allocates a new id.
    pub id: Option<kas_domain::BudgetId>,
    /// Who the budget applies to.
    pub scope: BudgetScope,
    /// Window kind.
    pub period: BudgetPeriod,
    /// Token cap; must be greater than 0.
    pub max_tokens: u64,
}

/// Totals and grouped rows for one usage window.
#[derive(Debug, Clone, PartialEq)]
pub struct UsageSummary {
    /// Tokens billed today in local time.
    pub today: u64,
    /// Tokens billed this local week (Monday start).
    pub this_week: u64,
    /// Grouped rows for the requested window.
    pub rows: Vec<UsageRow>,
    /// Last seven local days, oldest first.
    pub daily: Vec<DailyTokens>,
    /// Command output bytes for the same project and window.
    pub output: OutputBytes,
}

/// Ledger writes, summaries, budgets, spawn guard and event-log backfill.
pub struct UsageService {
    pub(super) deps: Deps,
    pub(super) repo: Arc<dyn UsageRepo>,
    pub(super) feed: Arc<dyn FeedRepo>,
    output_bytes: Mutex<Option<Arc<dyn OutputBytesRepo>>>,
    pub(super) offset: UtcOffset,
    agents: Mutex<Option<Weak<AgentService>>>,
    last_check: Mutex<HashMap<ProjectId, OffsetDateTime>>,
    last_changed: Mutex<HashMap<ProjectId, OffsetDateTime>>,
}

impl UsageService {
    /// Builds a service over shared deps, the usage repo and the project feed.
    #[must_use]
    pub fn new(
        deps: Deps,
        repo: Arc<dyn UsageRepo>,
        feed: Arc<dyn FeedRepo>,
        offset: UtcOffset,
    ) -> Arc<Self> {
        Arc::new(Self {
            deps,
            repo,
            feed,
            output_bytes: Mutex::new(None),
            offset,
            agents: Mutex::new(None),
            last_check: Mutex::new(HashMap::new()),
            last_changed: Mutex::new(HashMap::new()),
        })
    }

    /// Binds the agent service used to pause on an exceeded budget.
    pub fn bind_agents(&self, agents: &Arc<AgentService>) {
        *crate::services::lock(&self.agents) = Some(Arc::downgrade(agents));
    }

    /// Binds the command-output byte ledger used by [`UsageService::summary`].
    pub fn bind_output_bytes(&self, repo: Arc<dyn OutputBytesRepo>) {
        *crate::services::lock(&self.output_bytes) = Some(repo);
    }

    pub(super) fn output_bytes(&self) -> Option<Arc<dyn OutputBytesRepo>> {
        crate::services::lock(&self.output_bytes).clone()
    }

    pub(super) fn agents(&self) -> Option<Arc<AgentService>> {
        crate::services::lock(&self.agents)
            .as_ref()
            .and_then(Weak::upgrade)
    }

    /// Appends a ledger row for a billed turn and re-checks budgets.
    ///
    /// # Errors
    /// Storage failures while resolving the agent's task or writing the row.
    pub async fn record(
        &self,
        agent: &Agent,
        tokens: TokenUsage,
        at: OffsetDateTime,
    ) -> AppResult<()> {
        let task = assigned_task(&self.deps, agent).await?;
        let entry = kas_domain::UsageEntry::new(
            at,
            agent.project_id(),
            agent.id(),
            task,
            agent.role().clone(),
            (
                agent.model().provider.clone(),
                agent.model().model.as_str().to_owned(),
            ),
            tokens,
        );
        self.repo.append(&entry).await?;
        self.publish_changed(agent.project_id());
        self.check_budgets(agent.project_id(), true).await
    }

    pub(super) fn publish_changed(&self, project: ProjectId) {
        let now = self.deps.clock.now();
        let due = match crate::services::lock(&self.last_changed).get(&project) {
            Some(prev) => now - *prev >= CHANGED_THROTTLE,
            None => true,
        };
        if !due {
            return;
        }
        crate::services::lock(&self.last_changed).insert(project, now);
        self.deps
            .bus
            .publish(crate::AppEvent::UsageChanged { project });
    }

    pub(super) fn check_due(&self, project: ProjectId, force: bool) -> bool {
        if force {
            return true;
        }
        let now = self.deps.clock.now();
        match crate::services::lock(&self.last_check).get(&project) {
            Some(prev) => now - *prev >= CHECK_THROTTLE,
            None => true,
        }
    }

    pub(super) fn mark_check(&self, project: ProjectId) {
        crate::services::lock(&self.last_check).insert(project, self.deps.clock.now());
    }

    pub(super) fn now(&self) -> OffsetDateTime {
        self.deps.clock.now()
    }
}

pub(super) async fn assigned_task(
    deps: &Deps,
    agent: &Agent,
) -> AppResult<Option<kas_domain::TaskId>> {
    let tasks = deps.tasks.list_by_project(agent.project_id()).await?;
    let in_progress = tasks.iter().find(|task| {
        task.assignee() == Some(agent.id())
            && matches!(task.status(), kas_domain::TaskStatus::InProgress)
    });
    if let Some(task) = in_progress {
        return Ok(Some(task.id()));
    }
    Ok(tasks
        .iter()
        .find(|task| task.assignee() == Some(agent.id()))
        .map(kas_domain::Task::id))
}

pub(super) fn window_start(
    window: kas_domain::UsageWindow,
    now: OffsetDateTime,
    tz: UtcOffset,
) -> OffsetDateTime {
    window.start(now, tz)
}

/// Builds a status from a budget and the tokens used in the current period.
pub(super) fn status_of(
    budget: kas_domain::TokenBudget,
    used: u64,
    period_start: OffsetDateTime,
) -> kas_domain::BudgetStatus {
    kas_domain::BudgetStatus::new(budget, used, period_start)
}
