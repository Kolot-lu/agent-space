//! In-memory [`UsageRepo`].

use crate::AppResult;
use crate::ports::{TaskModelTokens, TaskRepo, UsageFilter, UsageRepo};
use crate::testing::util::lock;
use kas_domain::{
    BudgetId, BudgetLevel, BudgetScope, DailyTokens, ProjectId, TaskId, TokenBudget, TokenUsage,
    UsageEntry, UsageGroup,
};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use time::OffsetDateTime;

/// In-memory usage ledger and budgets.
pub struct FakeUsageRepo {
    entries: Mutex<Vec<UsageEntry>>,
    budgets: Mutex<HashMap<BudgetId, TokenBudget>>,
    warned: Mutex<HashMap<(BudgetId, i128), BudgetLevel>>,
    tasks: Option<Arc<dyn TaskRepo>>,
    budget_project: Mutex<HashMap<BudgetId, Option<ProjectId>>>,
}

impl FakeUsageRepo {
    /// Empty store.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(Vec::new()),
            budgets: Mutex::new(HashMap::new()),
            warned: Mutex::new(HashMap::new()),
            tasks: None,
            budget_project: Mutex::new(HashMap::new()),
        }
    }

    /// Looks up task projects when listing budgets for one project.
    #[must_use]
    pub fn with_tasks(tasks: Arc<dyn TaskRepo>) -> Self {
        Self {
            tasks: Some(tasks),
            ..Self::new()
        }
    }

    /// Drops ledger rows and project-scoped budgets of `project`. All-projects budgets stay.
    pub fn delete_by_project(&self, project: ProjectId) {
        lock(&self.entries).retain(|entry| entry.project() != project);
        let drop_ids: Vec<BudgetId> = lock(&self.budget_project)
            .iter()
            .filter_map(|(id, owner)| (*owner == Some(project)).then_some(*id))
            .collect();
        {
            let mut budgets = lock(&self.budgets);
            let mut owners = lock(&self.budget_project);
            let mut warned = lock(&self.warned);
            for id in drop_ids {
                budgets.remove(&id);
                owners.remove(&id);
                warned.retain(|(budget, _), _| *budget != id);
            }
        }
    }
}

impl Default for FakeUsageRepo {
    fn default() -> Self {
        Self::new()
    }
}

fn matches_filter(entry: &UsageEntry, filter: &UsageFilter) -> bool {
    if entry.at() < filter.since {
        return false;
    }
    if filter
        .project
        .is_some_and(|project| entry.project() != project)
    {
        return false;
    }
    if filter.task.is_some_and(|task| entry.task() != Some(task)) {
        return false;
    }
    if filter
        .role
        .as_ref()
        .is_some_and(|role| entry.role() != role)
    {
        return false;
    }
    true
}

fn budget_visible(
    budget: &TokenBudget,
    project: Option<ProjectId>,
    task_project: Option<ProjectId>,
) -> bool {
    let Some(project) = project else {
        return true;
    };
    match budget.scope() {
        BudgetScope::AllProjects => true,
        BudgetScope::Project(id) | BudgetScope::Role(id, _) => *id == project,
        BudgetScope::Task(_) => task_project == Some(project) || task_project.is_none(),
    }
}

#[async_trait::async_trait]
impl UsageRepo for FakeUsageRepo {
    async fn append(&self, entry: &UsageEntry) -> AppResult<()> {
        lock(&self.entries).push(entry.clone());
        Ok(())
    }

    async fn has_entries(&self, project: ProjectId) -> AppResult<bool> {
        Ok(lock(&self.entries)
            .iter()
            .any(|entry| entry.project() == project))
    }

    async fn totals(
        &self,
        filter: UsageFilter,
        group: UsageGroup,
    ) -> AppResult<Vec<(String, TokenUsage)>> {
        let mut map = BTreeMap::<String, TokenUsage>::new();
        for entry in lock(&self.entries)
            .iter()
            .filter(|row| matches_filter(row, &filter))
        {
            *map.entry(entry.group_key(group)).or_default() += entry.tokens();
        }
        Ok(map.into_iter().collect())
    }

    async fn daily(&self, filter: UsageFilter, days: u16) -> AppResult<Vec<DailyTokens>> {
        let samples: Vec<_> = lock(&self.entries)
            .iter()
            .filter(|row| matches_filter(row, &filter))
            .map(|entry| (entry.at(), entry.tokens().total()))
            .collect();
        Ok(DailyTokens::from_samples(samples, filter.offset, days))
    }

    async fn sum(&self, filter: UsageFilter) -> AppResult<u64> {
        Ok(lock(&self.entries)
            .iter()
            .filter(|row| matches_filter(row, &filter))
            .map(|entry| entry.tokens().total())
            .fold(0_u64, u64::saturating_add))
    }

    async fn task_model_totals(&self, filter: UsageFilter) -> AppResult<Vec<TaskModelTokens>> {
        let mut map: BTreeMap<(TaskId, String, String, String), TaskModelTokens> = BTreeMap::new();
        for entry in lock(&self.entries)
            .iter()
            .filter(|row| matches_filter(row, &filter))
        {
            let Some(task) = entry.task() else {
                continue;
            };
            let key = (
                task,
                entry.provider().as_str().to_owned(),
                entry.model().to_owned(),
                entry.role().as_str().to_owned(),
            );
            map.entry(key)
                .and_modify(|row| {
                    row.tokens = row.tokens.saturating_add(entry.tokens().total());
                    if entry.at() >= row.last_at {
                        row.last_at = entry.at();
                    }
                })
                .or_insert_with(|| TaskModelTokens {
                    task,
                    provider: entry.provider().clone(),
                    model: entry.model().to_owned(),
                    role: entry.role().clone(),
                    tokens: entry.tokens().total(),
                    last_at: entry.at(),
                });
        }
        Ok(map.into_values().collect())
    }

    async fn list_budgets(&self, project: Option<ProjectId>) -> AppResult<Vec<TokenBudget>> {
        let budgets: Vec<TokenBudget> = lock(&self.budgets).values().cloned().collect();
        let mut out = Vec::new();
        for budget in budgets {
            let task_project = task_project(self, &budget).await?;
            if budget_visible(&budget, project, task_project) {
                out.push(budget);
            }
        }
        out.sort_by_key(TokenBudget::id);
        Ok(out)
    }

    async fn get_budget(&self, id: BudgetId) -> AppResult<Option<TokenBudget>> {
        Ok(lock(&self.budgets).get(&id).cloned())
    }

    async fn save_budget(&self, budget: &TokenBudget) -> AppResult<()> {
        let owner = match budget.scope() {
            BudgetScope::AllProjects => None,
            BudgetScope::Project(project) | BudgetScope::Role(project, _) => Some(*project),
            BudgetScope::Task(_) => task_project(self, budget).await?,
        };
        lock(&self.budgets).insert(budget.id(), budget.clone());
        lock(&self.budget_project).insert(budget.id(), owner);
        Ok(())
    }

    async fn delete_budget(&self, id: BudgetId) -> AppResult<()> {
        lock(&self.budgets).remove(&id);
        lock(&self.budget_project).remove(&id);
        lock(&self.warned).retain(|(budget, _), _| *budget != id);
        Ok(())
    }

    async fn warned(
        &self,
        budget: BudgetId,
        period_start: OffsetDateTime,
    ) -> AppResult<Option<BudgetLevel>> {
        Ok(lock(&self.warned)
            .get(&(budget, period_start.unix_timestamp_nanos()))
            .copied())
    }

    async fn set_warned(
        &self,
        budget: BudgetId,
        period_start: OffsetDateTime,
        level: BudgetLevel,
    ) -> AppResult<()> {
        lock(&self.warned).insert((budget, period_start.unix_timestamp_nanos()), level);
        Ok(())
    }
}

async fn task_project(repo: &FakeUsageRepo, budget: &TokenBudget) -> AppResult<Option<ProjectId>> {
    let BudgetScope::Task(task) = budget.scope() else {
        return Ok(None);
    };
    let Some(tasks) = &repo.tasks else {
        return Ok(None);
    };
    Ok(tasks.get(*task).await?.map(|row| row.project_id()))
}
