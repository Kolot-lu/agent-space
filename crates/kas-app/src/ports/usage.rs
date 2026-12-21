//! Persistence for the token usage ledger and standing budgets.

use crate::AppResult;
use kas_domain::{
    BudgetId, BudgetLevel, DailyTokens, ProjectId, ProviderId, RoleName, TaskId, TokenBudget,
    TokenUsage, UsageEntry, UsageGroup,
};
use time::{OffsetDateTime, UtcOffset};

/// Filters for ledger reads. `project: None` means every project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageFilter {
    /// Restrict to one project; `None` is all projects.
    pub project: Option<ProjectId>,
    /// Inclusive lower bound on the event time.
    pub since: OffsetDateTime,
    /// Restrict to one task.
    pub task: Option<TaskId>,
    /// Restrict to one role.
    pub role: Option<RoleName>,
    /// Local offset used for daily buckets.
    pub offset: UtcOffset,
}

/// Token totals of one task for one (provider, model, role).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskModelTokens {
    /// Task the tokens belong to.
    pub task: TaskId,
    /// Provider of the launched model.
    pub provider: ProviderId,
    /// Model id as launched.
    pub model: String,
    /// Role of the agent at launch.
    pub role: RoleName,
    /// Sum of token totals for this group.
    pub tokens: u64,
    /// Latest ledger timestamp in the group.
    pub last_at: OffsetDateTime,
}

/// Persistence for billed usage rows, standing budgets and announced warning levels.
#[async_trait::async_trait]
pub trait UsageRepo: Send + Sync {
    /// Appends one ledger row.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn append(&self, entry: &UsageEntry) -> AppResult<()>;

    /// Whether `project` already has at least one ledger row.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn has_entries(&self, project: ProjectId) -> AppResult<bool>;

    /// Token totals grouped by `group`. Keys are ids or names as stored.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn totals(
        &self,
        filter: UsageFilter,
        group: UsageGroup,
    ) -> AppResult<Vec<(String, TokenUsage)>>;

    /// Local-day buckets for the last `days` days ending at the filter's implied now
    /// (`since` is the inclusive start).
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn daily(&self, filter: UsageFilter, days: u16) -> AppResult<Vec<DailyTokens>>;

    /// Sum of token totals matching `filter`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn sum(&self, filter: UsageFilter) -> AppResult<u64>;

    /// One row per (task, provider, model, role). Ledger rows without a task are skipped.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn task_model_totals(&self, filter: UsageFilter) -> AppResult<Vec<TaskModelTokens>>;

    /// Budgets. `None` returns every budget, including all-projects.
    /// `Some(project)` returns all-projects budgets plus that project's budgets.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list_budgets(&self, project: Option<ProjectId>) -> AppResult<Vec<TokenBudget>>;

    /// Loads one budget by id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn get_budget(&self, id: BudgetId) -> AppResult<Option<TokenBudget>>;

    /// Inserts or replaces a budget.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save_budget(&self, budget: &TokenBudget) -> AppResult<()>;

    /// Deletes a budget and its warning rows. Missing ids succeed.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn delete_budget(&self, id: BudgetId) -> AppResult<()>;

    /// Highest level already announced for this budget and period, if any.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn warned(
        &self,
        budget: BudgetId,
        period_start: OffsetDateTime,
    ) -> AppResult<Option<BudgetLevel>>;

    /// Records that `level` has been announced for this period.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn set_warned(
        &self,
        budget: BudgetId,
        period_start: OffsetDateTime,
        level: BudgetLevel,
    ) -> AppResult<()>;
}
