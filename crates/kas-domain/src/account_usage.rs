//! Latest account-usage snapshot for a provider account's limit windows.

use crate::ProviderId;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Where a usage snapshot was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageSource {
    /// ACP `quota/status` and `quota/status_update`.
    AcpQuota,
}

/// Whether a usage pool can be used now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsageMeter {
    /// Adapter meter id (`five_hour`, `seven_day`, `monthly_cap`, …).
    pub id: String,
    /// Human-readable meter label.
    pub label: String,
    /// Classified window kind.
    pub kind: UsageMeterKind,
    /// ISO-8601 duration as sent (`PT5H`, `P7D`), when reported.
    pub window: Option<String>,
    /// Percent of the limit used; may exceed 100. `None` means unknown.
    pub used_percent: Option<f64>,
    /// Known reset instant, when the provider reported one.
    pub resets_at: Option<OffsetDateTime>,
    /// How close the meter is to its limit.
    pub status: UsageMeterStatus,
}

/// One allowance that usage counts against.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsagePool {
    /// Adapter pool id (`plan`, `seven_day_opus`, `extra_usage`, …).
    pub id: String,
    /// Human-readable pool label.
    pub label: String,
    /// Whether the pool can be used now.
    pub state: UsagePoolState,
    /// Optional plain-text description (for example why the pool is unavailable).
    pub description: Option<String>,
    /// Model scope for per-model pools (`opus`), else `None`.
    pub scope: Option<String>,
    /// Meters in display order.
    pub meters: Vec<UsageMeter>,
}

/// Latest usage snapshot for one provider account.
///
/// v1 keys the snapshot by [`Self::provider`]; the reading carries no account id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccountUsage {
    /// Provider whose account was read.
    pub provider: ProviderId,
    /// Source of the reading.
    pub source: UsageSource,
    /// When the snapshot was observed.
    pub observed_at: OffsetDateTime,
    /// Pools in display order. An empty list is not a stored snapshot.
    pub pools: Vec<UsagePool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_5h_serializes_like_limit_kind() {
        let json = serde_json::to_value(UsageMeterKind::Window5h).expect("json");
        assert_eq!(json, serde_json::json!("window_5h"));
    }

    #[test]
    fn account_usage_round_trips_optional_fields() {
        let usage = AccountUsage {
            provider: ProviderId::new("claude").expect("provider"),
            source: UsageSource::AcpQuota,
            observed_at: OffsetDateTime::UNIX_EPOCH,
            pools: vec![UsagePool {
                id: "extra_usage".into(),
                label: "Extra usage".into(),
                state: UsagePoolState::Unavailable,
                description: Some("Disabled by policy".into()),
                scope: Some("sonnet".into()),
                meters: vec![UsageMeter {
                    id: "daily".into(),
                    label: "Daily cap".into(),
                    kind: UsageMeterKind::Daily,
                    window: Some("P1D".into()),
                    used_percent: Some(120.5),
                    resets_at: None,
                    status: UsageMeterStatus::Warning,
                }],
            }],
        };
        let json = serde_json::to_string(&usage).expect("encode");
        let back: AccountUsage = serde_json::from_str(&json).expect("decode");
        assert_eq!(back, usage);
    }
}
