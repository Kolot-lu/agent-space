//! Sample account-usage snapshots for tests.

#![allow(clippy::expect_used, clippy::missing_panics_doc)]

use crate::{AccountUsageProbe, AppError, AppResult, ConnectedProviders};
use kas_domain::{
    AccountUsage, ProviderId, UsageMeter, UsageMeterKind, UsageMeterStatus, UsagePool,
    UsagePoolState, UsageSource,
};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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

/// Probe that counts reads, returns [`sample_account_usage`] and can be told to fail.
#[derive(Default)]
pub struct CountingUsageProbe {
    reads: AtomicUsize,
    fail: AtomicBool,
}

impl CountingUsageProbe {
    /// How many reads were asked for.
    #[must_use]
    pub fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    /// Makes every later read fail (or succeed again).
    pub fn set_failing(&self, failing: bool) {
        self.fail.store(failing, Ordering::SeqCst);
    }
}

#[async_trait::async_trait]
impl AccountUsageProbe for CountingUsageProbe {
    async fn read(&self, _provider: &ProviderId) -> AppResult<Option<AccountUsage>> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        if self.fail.load(Ordering::SeqCst) {
            return Err(AppError::Provider("down".to_owned()));
        }
        Ok(Some(sample_account_usage()))
    }
}

/// Connected providers fixed to `claude`.
pub struct ClaudeConnected;

#[async_trait::async_trait]
impl ConnectedProviders for ClaudeConnected {
    async fn connected(&self) -> Vec<ProviderId> {
        vec![sample_account_usage().provider]
    }
}
