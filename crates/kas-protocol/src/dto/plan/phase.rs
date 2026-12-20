//! Plan phases, derived progress and duration forecasts.

use crate::ids::{PhaseId, ProjectId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Derived status of a node or phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum NodeStatus {
    /// No linked tasks.
    Empty,
    /// Every linked task is still todo.
    Todo,
    /// At least one task has left todo, and not every task is done.
    InProgress,
    /// A linked task is blocked, or a node mismatch is unaccepted.
    NeedsYou,
    /// Every linked task is done.
    Done,
}

/// Derived progress of a node, phase or the whole product.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
pub struct Progress {
    /// Derived status.
    pub status: NodeStatus,
    /// Weighted percent complete, `0..=100`.
    pub percent: u8,
    /// Distinct linked tasks.
    pub tasks_total: u32,
    /// Linked tasks in done.
    pub tasks_done: u32,
    /// Sum of task weights.
    pub hours_total: f64,
    /// Sum of weight × task progress.
    pub hours_done: f64,
}

/// How much history the forecast is based on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// Fewer than 10 usable samples.
    Low,
    /// At least 10 and fewer than 30 usable samples.
    Medium,
    /// At least 30 usable samples.
    High,
}

/// Monte Carlo duration forecast in agent working hours.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
pub struct Forecast {
    /// Median makespan.
    pub p50_hours: f64,
    /// 85th-percentile makespan.
    pub p85_hours: f64,
    /// Usable history samples that fed the forecast.
    pub samples: u32,
    /// Confidence derived from `samples`.
    pub confidence: Confidence,
}

/// Stored phase on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlanPhase {
    /// Phase id.
    pub id: PhaseId,
    /// Owning project.
    pub project_id: ProjectId,
    /// 1-based number, unique per project.
    pub number: u32,
    /// Name.
    pub name: String,
    /// Goal.
    pub goal: String,
    /// Exit criteria.
    pub exit_criteria: Vec<String>,
    /// Creation time as Unix milliseconds.
    pub created_at: UnixMillis,
}

/// Fields for creating or updating a phase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlanPhaseInput {
    /// 1-based number. Omitted means append.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub number: Option<u32>,
    /// Name.
    pub name: String,
    /// Goal.
    pub goal: String,
    /// Exit criteria.
    pub exit_criteria: Vec<String>,
}
