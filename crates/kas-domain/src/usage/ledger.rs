//! Ledger rows and read-model types for token usage.

use super::TokenUsage;
use crate::{AgentId, ProjectId, ProviderId, RoleName, TaskId};
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};

/// One billed usage event, stored as a ledger row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageEntry {
    at: OffsetDateTime,
    project: ProjectId,
    agent: AgentId,
    task: Option<TaskId>,
    role: RoleName,
    provider: ProviderId,
    model: String,
    tokens: TokenUsage,
}

impl UsageEntry {
    /// Builds a row from already-typed fields.
    #[must_use]
    pub fn new(
        at: OffsetDateTime,
        project: ProjectId,
        agent: AgentId,
        task: Option<TaskId>,
        role: RoleName,
        launched: (ProviderId, String),
        tokens: TokenUsage,
    ) -> Self {
        Self {
            at,
            project,
            agent,
            task,
            role,
            provider: launched.0,
            model: launched.1,
            tokens,
        }
    }

    /// When the billed event happened.
    #[must_use]
    pub const fn at(&self) -> OffsetDateTime {
        self.at
    }

    /// Project that owns the agent.
    #[must_use]
    pub const fn project(&self) -> ProjectId {
        self.project
    }

    /// Agent that billed the tokens.
    #[must_use]
    pub const fn agent(&self) -> AgentId {
        self.agent
    }

    /// Task assigned at the time, if any.
    #[must_use]
    pub const fn task(&self) -> Option<TaskId> {
        self.task
    }

    /// Role of the agent at launch.
    #[must_use]
    pub fn role(&self) -> &RoleName {
        &self.role
    }

    /// Provider of the launched model.
    #[must_use]
    pub fn provider(&self) -> &ProviderId {
        &self.provider
    }

    /// Model id as launched.
    #[must_use]
    pub fn model(&self) -> &str {
        &self.model
    }

    /// Tokens billed on this event.
    #[must_use]
    pub const fn tokens(&self) -> TokenUsage {
        self.tokens
    }

    /// Stable grouping key for `group` (id, name, or empty when the task is absent).
    #[must_use]
    pub fn group_key(&self, group: UsageGroup) -> String {
        match group {
            UsageGroup::Project => self.project.to_string(),
            UsageGroup::Role => self.role.as_str().to_owned(),
            UsageGroup::Agent => self.agent.to_string(),
            UsageGroup::Task => self.task.map_or_else(String::new, |id| id.to_string()),
            UsageGroup::Model => self.model.clone(),
        }
    }
}

/// How a usage summary is grouped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageGroup {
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageWindow {
    /// Local calendar day of `now`.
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

impl UsageWindow {
    /// Inclusive start of this window in local time, as UTC.
    #[must_use]
    pub fn start(self, now: OffsetDateTime, tz: time::UtcOffset) -> OffsetDateTime {
        match self {
            Self::Today => BudgetPeriodStart::day(now, tz),
            Self::Last7Days => {
                let today = BudgetPeriodStart::day(now, tz);
                today - time::Duration::days(6)
            }
            Self::ThisWeek => BudgetPeriodStart::week(now, tz),
            Self::ThisMonth => BudgetPeriodStart::month(now, tz),
            Self::All => OffsetDateTime::UNIX_EPOCH,
        }
    }
}

/// Shared local-calendar helpers for windows and budget periods.
pub(crate) struct BudgetPeriodStart;

impl BudgetPeriodStart {
    pub(crate) fn day(now: OffsetDateTime, tz: time::UtcOffset) -> OffsetDateTime {
        midnight(now.to_offset(tz).date(), tz)
    }

    pub(crate) fn week(now: OffsetDateTime, tz: time::UtcOffset) -> OffsetDateTime {
        let local = now.to_offset(tz).date();
        let back = i64::from(local.weekday().number_days_from_monday());
        midnight(local - time::Duration::days(back), tz)
    }

    pub(crate) fn month(now: OffsetDateTime, tz: time::UtcOffset) -> OffsetDateTime {
        let local = now.to_offset(tz).date();
        let first = Date::from_calendar_date(local.year(), local.month(), 1).unwrap_or(local);
        midnight(first, tz)
    }
}

fn midnight(day: Date, tz: time::UtcOffset) -> OffsetDateTime {
    day.midnight().assume_offset(tz)
}

/// One grouped total in a usage summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsageRow {
    key: String,
    label: String,
    tokens: TokenUsage,
    share_percent: f64,
}

impl UsageRow {
    /// Builds a grouped row.
    #[must_use]
    pub fn new(key: String, label: String, tokens: TokenUsage, share_percent: f64) -> Self {
        Self {
            key,
            label,
            tokens,
            share_percent,
        }
    }

    /// Stable grouping key (id or name).
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Display label; falls back to the key when the entity is gone.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Tokens in this group.
    #[must_use]
    pub const fn tokens(&self) -> TokenUsage {
        self.tokens
    }

    /// Share of the window total, 0–100.
    #[must_use]
    pub const fn share_percent(&self) -> f64 {
        self.share_percent
    }
}

/// Tokens billed on one local calendar day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DailyTokens {
    day: Date,
    total: u64,
}

impl DailyTokens {
    /// Builds a daily bucket.
    #[must_use]
    pub const fn new(day: Date, total: u64) -> Self {
        Self { day, total }
    }

    /// Local calendar day.
    #[must_use]
    pub const fn day(&self) -> Date {
        self.day
    }

    /// Token total for that day.
    #[must_use]
    pub const fn total(&self) -> u64 {
        self.total
    }

    /// Local-day buckets of `(at, tokens)`, oldest first, truncated to the last `days`.
    #[must_use]
    pub fn from_samples(
        samples: impl IntoIterator<Item = (OffsetDateTime, u64)>,
        offset: time::UtcOffset,
        days: u16,
    ) -> Vec<Self> {
        let mut map = std::collections::BTreeMap::<Date, u64>::new();
        for (at, tokens) in samples {
            let day = at.to_offset(offset).date();
            let slot = map.entry(day).or_insert(0);
            *slot = slot.saturating_add(tokens);
        }
        let mut out: Vec<Self> = map
            .into_iter()
            .map(|(day, total)| Self::new(day, total))
            .collect();
        if days > 0 && out.len() > usize::from(days) {
            out.drain(..out.len() - usize::from(days));
        }
        out
    }
}
