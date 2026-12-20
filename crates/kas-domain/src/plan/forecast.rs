//! Forecast types. Monte Carlo sampling is implemented with the plan service.

use crate::{ProviderId, RoleName, TaskId};
use serde::{Deserialize, Serialize};

/// One finished-task duration used as a forecast sample.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DurationSample {
    /// Role that owned the finished task.
    pub role: RoleName,
    /// Provider that ran the task, if known.
    pub provider: Option<ProviderId>,
    /// Estimated hours at planning time.
    pub estimate_hours: f64,
    /// Observed hours (active time, or wall time when active time is zero).
    pub actual_hours: f64,
}

/// One remaining task in a forecast schedule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemainingTask {
    /// Task identifier.
    pub id: TaskId,
    /// Role that will own the work.
    pub role: RoleName,
    /// Provider expected to run the task, if known.
    pub provider: Option<ProviderId>,
    /// Estimated hours.
    pub estimate_hours: f64,
    /// Tasks that must finish first. Ids outside the remaining set are ignored.
    pub depends_on: Vec<TaskId>,
}

/// How much history the forecast is based on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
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
