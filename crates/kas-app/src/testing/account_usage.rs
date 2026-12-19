//! Sample account-usage snapshots for tests.

#![allow(clippy::expect_used, clippy::missing_panics_doc)]

use kas_domain::{
    AccountUsage, ProviderId, UsageMeter, UsageMeterKind, UsageMeterStatus, UsagePool,
    UsagePoolState, UsageSource,
};
use time::OffsetDateTime;

/// Claude plan snapshot with a 5-hour meter at 62%.
///
/// # Panics
/// Panics when `"claude"` is not a valid provider id.
#[must_use]
pub fn sample_account_usage() -> AccountUsage {
    AccountUsage {
        provider: ProviderId::new("claude").expect("provider"),
        source: UsageSource::AcpQuota,
        observed_at: OffsetDateTime::UNIX_EPOCH,
        pools: vec![UsagePool {
            id: "plan".to_owned(),
            label: "Plan usage".to_owned(),
            state: UsagePoolState::Available,
            description: None,
            scope: None,
            meters: vec![UsageMeter {
                id: "five_hour".to_owned(),
                label: "5-hour limit".to_owned(),
                kind: UsageMeterKind::Window5h,
                window: Some("PT5H".to_owned()),
                used_percent: Some(62.0),
                resets_at: None,
                status: UsageMeterStatus::Ok,
            }],
        }],
    }
}
