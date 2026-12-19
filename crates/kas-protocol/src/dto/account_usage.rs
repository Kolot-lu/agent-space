//! Account-usage snapshot DTOs mirrored from the domain shape.

use crate::ids::UnixMillis;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where a usage snapshot was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum UsageSource {
    /// ACP quota methods.
    AcpQuota,
}

/// Whether a usage pool can be used now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum UsagePoolState {
    /// The pool can be used.
    Available,
    /// The pool cannot be used for a setting or policy reason.
    Unavailable,
    /// A limit of the pool has been reached.
    Exhausted,
    /// The agent did not report a recognized state.
    Unknown,
}

/// Kind of a usage meter window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum UsageMeterKind {
    /// Rolling 5-hour usage window.
    #[serde(rename = "window_5h")]
    Window5h,
    /// Weekly usage window.
    Weekly,
    /// Daily usage window.
    Daily,
    /// Monthly usage window or spend cap.
    Monthly,
    /// Short-term rate limit.
    RateLimit,
    /// Window kind that could not be classified.
    Unknown,
}

/// How close a meter is to its limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum UsageMeterStatus {
    /// Within the limit.
    Ok,
    /// Close to the limit.
    Warning,
    /// The limit has been reached.
    Exceeded,
    /// The agent did not report a recognized status.
    Unknown,
}

/// One measurement of a usage pool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageMeterDto {
    /// Adapter meter id.
    pub id: String,
    /// Human-readable meter label.
    pub label: String,
    /// Classified window kind.
    pub kind: UsageMeterKind,
    /// ISO-8601 duration as sent, when reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub window: Option<String>,
    /// Percent of the limit used; may exceed 100. Omitted means unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub used_percent: Option<f64>,
    /// Known reset time as Unix milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub resets_at: Option<UnixMillis>,
    /// How close the meter is to its limit.
    pub status: UsageMeterStatus,
}

/// One allowance that usage counts against.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsagePoolDto {
    /// Adapter pool id.
    pub id: String,
    /// Human-readable pool label.
    pub label: String,
    /// Whether the pool can be used now.
    pub state: UsagePoolState,
    /// Optional plain-text description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    /// Model scope for per-model pools.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub scope: Option<String>,
    /// Meters in display order.
    pub meters: Vec<UsageMeterDto>,
}

/// Latest usage snapshot for one provider account.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct AccountUsageDto {
    /// Provider id whose account was read.
    pub provider: String,
    /// Source of the reading.
    pub source: UsageSource,
    /// When the snapshot was observed, as Unix milliseconds.
    pub observed_at: UnixMillis,
    /// Pools in display order.
    pub pools: Vec<UsagePoolDto>,
}
