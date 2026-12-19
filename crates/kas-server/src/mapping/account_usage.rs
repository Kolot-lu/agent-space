//! Domain account-usage snapshots → protocol DTOs.

use super::time::unix_millis;
use kas_domain::{
    AccountUsage, UsageMeter, UsageMeterKind, UsageMeterStatus, UsagePool, UsagePoolState,
    UsageSource,
};
use kas_protocol::{
    AccountUsageDto, UsageMeterDto, UsageMeterKind as WireMeterKind,
    UsageMeterStatus as WireMeterStatus, UsagePoolDto, UsagePoolState as WirePoolState,
    UsageSource as WireSource,
};

/// Maps a stored account-usage snapshot into the wire DTO.
#[must_use]
pub(crate) fn account_usage(usage: &AccountUsage) -> AccountUsageDto {
    AccountUsageDto {
        provider: usage.provider.to_string(),
        source: usage_source(usage.source),
        observed_at: unix_millis(usage.observed_at),
        pools: usage.pools.iter().map(usage_pool).collect(),
    }
}

fn usage_source(source: UsageSource) -> WireSource {
    match source {
        UsageSource::AcpQuota => WireSource::AcpQuota,
    }
}

fn usage_pool(pool: &UsagePool) -> UsagePoolDto {
    UsagePoolDto {
        id: pool.id.clone(),
        label: pool.label.clone(),
        state: pool_state(pool.state),
        description: pool.description.clone(),
        scope: pool.scope.clone(),
        meters: pool.meters.iter().map(usage_meter).collect(),
    }
}

fn usage_meter(meter: &UsageMeter) -> UsageMeterDto {
    UsageMeterDto {
        id: meter.id.clone(),
        label: meter.label.clone(),
        kind: meter_kind(meter.kind),
        window: meter.window.clone(),
        used_percent: meter.used_percent,
        resets_at: meter.resets_at.map(unix_millis),
        status: meter_status(meter.status),
    }
}

fn pool_state(state: UsagePoolState) -> WirePoolState {
    match state {
        UsagePoolState::Available => WirePoolState::Available,
        UsagePoolState::Unavailable => WirePoolState::Unavailable,
        UsagePoolState::Exhausted => WirePoolState::Exhausted,
        UsagePoolState::Unknown => WirePoolState::Unknown,
    }
}

fn meter_kind(kind: UsageMeterKind) -> WireMeterKind {
    match kind {
        UsageMeterKind::Window5h => WireMeterKind::Window5h,
        UsageMeterKind::Weekly => WireMeterKind::Weekly,
        UsageMeterKind::Daily => WireMeterKind::Daily,
        UsageMeterKind::Monthly => WireMeterKind::Monthly,
        UsageMeterKind::RateLimit => WireMeterKind::RateLimit,
        UsageMeterKind::Unknown => WireMeterKind::Unknown,
    }
}

fn meter_status(status: UsageMeterStatus) -> WireMeterStatus {
    match status {
        UsageMeterStatus::Ok => WireMeterStatus::Ok,
        UsageMeterStatus::Warning => WireMeterStatus::Warning,
        UsageMeterStatus::Exceeded => WireMeterStatus::Exceeded,
        UsageMeterStatus::Unknown => WireMeterStatus::Unknown,
    }
}
