//! Standing token budgets, levels and period windows.

use super::ledger::BudgetPeriodStart;
use crate::{BudgetId, DomainError, ProjectId, RoleName, TaskId};
use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, UtcOffset};

/// Who a standing budget applies to.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BudgetScope {
    /// Every project on this device.
    AllProjects,
    /// One project.
    Project(ProjectId),
    /// One role inside a project.
    Role(ProjectId, RoleName),
    /// One task.
    Task(TaskId),
}

/// How long a budget's window lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BudgetPeriod {
    /// Local calendar day.
    Day,
    /// Local week starting Monday.
    Week,
    /// Local calendar month.
    Month,
    /// Lifetime of the scope.
    Total,
}

/// A standing token cap. Fields are private; constructors validate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenBudget {
    id: BudgetId,
    scope: BudgetScope,
    period: BudgetPeriod,
    max_tokens: u64,
}

impl TokenBudget {
    /// Builds a budget after validating `max_tokens`.
    ///
    /// # Errors
    /// [`DomainError::Invalid`] when `max_tokens` is 0.
    pub fn new(
        id: BudgetId,
        scope: BudgetScope,
        period: BudgetPeriod,
        max_tokens: u64,
    ) -> Result<Self, DomainError> {
        if max_tokens == 0 {
            return Err(DomainError::Invalid {
                field: "max_tokens",
                reason: "must be greater than 0",
            });
        }
        Ok(Self {
            id,
            scope,
            period,
            max_tokens,
        })
    }

    /// Budget identifier.
    #[must_use]
    pub const fn id(&self) -> BudgetId {
        self.id
    }

    /// Who the budget applies to.
    #[must_use]
    pub fn scope(&self) -> &BudgetScope {
        &self.scope
    }

    /// Window kind.
    #[must_use]
    pub const fn period(&self) -> BudgetPeriod {
        self.period
    }

    /// Token cap.
    #[must_use]
    pub const fn max_tokens(&self) -> u64 {
        self.max_tokens
    }

    /// Start of the current period in local time. `Total` is the Unix epoch.
    #[must_use]
    pub fn window_start(&self, now: OffsetDateTime, tz: UtcOffset) -> OffsetDateTime {
        match self.period {
            BudgetPeriod::Day => BudgetPeriodStart::day(now, tz),
            BudgetPeriod::Week => BudgetPeriodStart::week(now, tz),
            BudgetPeriod::Month => BudgetPeriodStart::month(now, tz),
            BudgetPeriod::Total => OffsetDateTime::UNIX_EPOCH,
        }
    }
}

/// How close usage is to a budget cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BudgetLevel {
    /// Below 80 %.
    Ok,
    /// At least 80 % and below 100 %.
    Warning,
    /// At least 100 %.
    Exceeded,
}

impl BudgetLevel {
    /// The only 80 / 100 % rule.
    #[must_use]
    pub fn of(used: u64, max: u64) -> Self {
        if max == 0 {
            return Self::Exceeded;
        }
        let used = u128::from(used);
        let max = u128::from(max);
        if used >= max {
            Self::Exceeded
        } else if used.saturating_mul(100) >= max.saturating_mul(80) {
            Self::Warning
        } else {
            Self::Ok
        }
    }
}

/// Current use of one standing budget.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BudgetStatus {
    budget: TokenBudget,
    used: u64,
    percent: f64,
    level: BudgetLevel,
    period_start: OffsetDateTime,
}

impl BudgetStatus {
    /// Builds a status from a budget and the tokens used in the current period.
    #[must_use]
    pub fn new(budget: TokenBudget, used: u64, period_start: OffsetDateTime) -> Self {
        let max = budget.max_tokens();
        let percent = token_percent(used, max);
        let level = BudgetLevel::of(used, max);
        Self {
            budget,
            used,
            percent,
            level,
            period_start,
        }
    }

    /// The budget this status describes.
    #[must_use]
    pub fn budget(&self) -> &TokenBudget {
        &self.budget
    }

    /// Tokens used in the current period.
    #[must_use]
    pub const fn used(&self) -> u64 {
        self.used
    }

    /// `used / max * 100`.
    #[must_use]
    pub const fn percent(&self) -> f64 {
        self.percent
    }

    /// Ok, Warning or Exceeded.
    #[must_use]
    pub const fn level(&self) -> BudgetLevel {
        self.level
    }

    /// Start of the current period.
    #[must_use]
    pub const fn period_start(&self) -> OffsetDateTime {
        self.period_start
    }
}

/// `part / whole * 100`, or `0` when `whole` is 0.
#[must_use]
pub fn token_percent(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        0.0
    } else {
        tokens_as_f64(part) * 100.0 / tokens_as_f64(whole)
    }
}

fn tokens_as_f64(value: u64) -> f64 {
    let high = u32::try_from(value >> 32).unwrap_or(u32::MAX);
    let low = u32::try_from(value & u64::from(u32::MAX)).unwrap_or(u32::MAX);
    f64::from(high).mul_add(4_294_967_296.0, f64::from(low))
}
