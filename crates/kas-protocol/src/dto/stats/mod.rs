//! Model stats DTOs. Tokens only: no cost fields. Durations are milliseconds.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Time window for model stats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum StatsWindowDto {
    /// The last seven local days, including today.
    Last7Days,
    /// The last thirty local days, including today.
    Last30Days,
    /// Lifetime of the scope.
    All,
}

/// Average active time per size bucket, in milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SizeDurationsDto {
    /// Average active time of small tasks.
    pub s: Option<u64>,
    /// Average active time of medium tasks.
    pub m: Option<u64>,
    /// Average active time of large tasks.
    pub l: Option<u64>,
}

/// Aggregated stats for one (provider, model, role).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ModelStatsRowDto {
    /// Provider of the launched model.
    pub provider: String,
    /// Model id as launched.
    pub model: String,
    /// Role of the attributed tasks.
    pub role: String,
    /// Finished tasks in the row.
    pub tasks: u32,
    /// Share of tasks with zero send-backs, 0–100.
    pub first_pass_percent: f64,
    /// Mean send-backs per task.
    pub rework_avg: f64,
    /// Mean active time per size bucket.
    pub active_avg: SizeDurationsDto,
    /// True when any task in the row used the wall-clock fallback.
    pub active_estimated: bool,
    /// Rounded mean tokens per task.
    pub tokens_per_task: u64,
}

/// Suggestion to switch a role to another model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ModelHintDto {
    /// Role the hint applies to.
    pub role: String,
    /// Suggested provider.
    pub suggested_provider: String,
    /// Suggested model id.
    pub suggested_model: String,
    /// Current provider from settings.
    pub current_provider: String,
    /// Current model id from settings.
    pub current_model: String,
    /// Tokens per task of the suggested model.
    pub suggested_tokens_per_task: u64,
    /// Tokens per task of the current model.
    pub current_tokens_per_task: u64,
    /// First-pass percent of the suggested model.
    pub suggested_first_pass: f64,
    /// First-pass percent of the current model.
    pub current_first_pass: f64,
}

/// Rows, hints and the count of Done tasks with no ledger rows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ModelStatsDto {
    /// Rows sorted by role, then tasks descending.
    pub rows: Vec<ModelStatsRowDto>,
    /// At most one hint per role.
    pub hints: Vec<ModelHintDto>,
    /// Done tasks in the window that had no ledger rows.
    pub unattributed: u32,
}
