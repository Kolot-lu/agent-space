//! Token usage ledger and standing-budget DTOs. Tokens only: no cost fields.

use crate::dto::TokenUsage;
use crate::ids::{BudgetId, ProjectId, TaskId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How a usage summary is grouped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum UsageGroupDto {
    /// One row per project.
    Project,
    /// One row per role.
    Role,
    /// One row per agent.
    Agent,
    /// One row per task.
    Task,
    /// One row per model id.
    Model,
}

/// Time window for a usage summary. Local day boundaries; weeks start Monday.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum UsageWindowDto {
    /// Local calendar day of now.
    Today,
    /// The last seven local days, including today.
    Last7Days,
    /// Local week starting Monday.
    ThisWeek,
    /// Local calendar month.
    ThisMonth,
    /// Lifetime of the scope.
    All,
}

/// One grouped total in a usage summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageRowDto {
    /// Group key (id or name as stored).
    pub key: String,
    /// Display label; falls back to the key when the entity is gone.
    pub label: String,
    /// Tokens in this group.
    pub tokens: TokenUsage,
    /// Share of the window total, 0–100.
    pub share_percent: f64,
}

/// Tokens billed on one local calendar day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DailyTokensDto {
    /// Local calendar day as `YYYY-MM-DD`.
    pub day: String,
    /// Token total for that day.
    pub total: u64,
}

/// Totals and grouped rows for one usage window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageSummaryDto {
    /// Tokens billed today in local time.
    pub today: u64,
    /// Tokens billed this local week (Monday start).
    pub this_week: u64,
    /// Grouped rows for the requested window.
    pub rows: Vec<UsageRowDto>,
    /// Last seven local days, oldest first.
    pub daily: Vec<DailyTokensDto>,
    /// Command output bytes printed in this window.
    pub output_raw_bytes: u64,
    /// Command output bytes handed to agents in this window.
    pub output_delivered_bytes: u64,
}

/// Who a standing budget applies to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BudgetScopeDto {
    /// Every project on this device.
    AllProjects,
    /// One project.
    Project {
        /// Owning project.
        project: ProjectId,
    },
    /// One role inside a project.
    Role {
        /// Owning project.
        project: ProjectId,
        /// Role name.
        role: String,
    },
    /// One task.
    Task {
        /// Task the budget covers.
        task: TaskId,
    },
}

/// How long a budget's window lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BudgetPeriodDto {
    /// Local calendar day.
    Day,
    /// Local week starting Monday.
    Week,
    /// Local calendar month.
    Month,
    /// Lifetime of the scope.
    Total,
}

/// A standing token cap on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TokenBudgetDto {
    /// Budget id.
    pub id: BudgetId,
    /// Who the budget applies to.
    pub scope: BudgetScopeDto,
    /// Window kind.
    pub period: BudgetPeriodDto,
    /// Token cap; must be greater than 0.
    pub max_tokens: u64,
}

/// Input for creating or replacing a standing budget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BudgetInputDto {
    /// Existing id when replacing; omitted allocates a new id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub id: Option<BudgetId>,
    /// Who the budget applies to.
    pub scope: BudgetScopeDto,
    /// Window kind.
    pub period: BudgetPeriodDto,
    /// Token cap; must be greater than 0.
    pub max_tokens: u64,
}

/// How close usage is to a budget cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BudgetLevelDto {
    /// Below 80 %.
    Ok,
    /// At least 80 % and below 100 %.
    Warning,
    /// At least 100 %.
    Exceeded,
}

/// Current use of one standing budget.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct BudgetStatusDto {
    /// The budget this status describes.
    pub budget: TokenBudgetDto,
    /// Tokens used in the current period.
    pub used: u64,
    /// `used / max * 100`.
    pub percent: f64,
    /// Ok, Warning or Exceeded.
    pub level: BudgetLevelDto,
    /// Start of the current period.
    pub period_start: UnixMillis,
}
