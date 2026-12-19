//! ACP quota snapshots mapped into domain [`AccountUsage`].

use agent_client_protocol::Agent;
use agent_client_protocol::v1::schema::{
    QuotaMeter, QuotaMeterStatus, QuotaPool, QuotaPoolState, QuotaStatusRequest,
};
use kas_app::EventSink;
use kas_domain::{
    AccountUsage, ProviderId, UsageMeter, UsageMeterKind, UsageMeterStatus as DomainMeterStatus,
    UsagePool, UsagePoolState as DomainPoolState, UsageSource,
};
use std::sync::Arc;
use std::time::Duration;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// Default interval between `quota/status` refreshes while a session lives.
pub(crate) const DEFAULT_QUOTA_REFRESH: Duration = Duration::from_mins(5);

/// Bound for one `quota/status` round-trip. The adapter's usage read is HTTP underneath.
pub(crate) const QUOTA_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Maps a non-empty quota snapshot. Empty pools are dropped.
#[must_use]
pub(crate) fn map_snapshot(
    provider: ProviderId,
    pools: &[QuotaPool],
    observed_at: OffsetDateTime,
) -> Option<AccountUsage> {
    if pools.is_empty() {
        return None;
    }
    Some(AccountUsage {
        provider,
        source: UsageSource::AcpQuota,
        observed_at,
        pools: pools.iter().map(map_pool).collect(),
    })
}

fn map_pool(pool: &QuotaPool) -> UsagePool {
    let id = pool.pool_id.to_string();
    UsagePool {
        label: pool.label.clone().unwrap_or_else(|| id.clone()),
        state: map_pool_state(pool.state.as_ref()),
        description: pool.description.clone(),
        scope: pool_scope(&id),
        meters: pool.meters.iter().map(map_meter).collect(),
        id,
    }
}

fn map_meter(meter: &QuotaMeter) -> UsageMeter {
    let id = meter.meter_id.to_string();
    UsageMeter {
        label: meter.label.clone().unwrap_or_else(|| id.clone()),
        kind: meter_kind(meter.window.as_deref(), &id),
        window: meter.window.clone(),
        used_percent: meter.used_percent,
        resets_at: meter.resets_at.as_deref().and_then(parse_resets_at),
        status: map_meter_status(meter.status.as_ref()),
        id,
    }
}

fn meter_kind(window: Option<&str>, meter_id: &str) -> UsageMeterKind {
    match window {
        Some("PT5H") => UsageMeterKind::Window5h,
        Some("P7D") => UsageMeterKind::Weekly,
        Some("P1D") => UsageMeterKind::Daily,
        Some("P1M") => UsageMeterKind::Monthly,
        _ if meter_id == "monthly_cap" => UsageMeterKind::Monthly,
        _ => UsageMeterKind::Unknown,
    }
}

fn pool_scope(pool_id: &str) -> Option<String> {
    pool_id
        .strip_prefix("seven_day_")
        .filter(|model| !model.is_empty())
        .map(ToOwned::to_owned)
}

fn map_pool_state(state: Option<&QuotaPoolState>) -> DomainPoolState {
    match state {
        Some(QuotaPoolState::Available) => DomainPoolState::Available,
        Some(QuotaPoolState::Unavailable) => DomainPoolState::Unavailable,
        Some(QuotaPoolState::Exhausted) => DomainPoolState::Exhausted,
        _ => DomainPoolState::Unknown,
    }
}

fn map_meter_status(status: Option<&QuotaMeterStatus>) -> DomainMeterStatus {
    match status {
        Some(QuotaMeterStatus::Ok) => DomainMeterStatus::Ok,
        Some(QuotaMeterStatus::Warning) => DomainMeterStatus::Warning,
        Some(QuotaMeterStatus::Exceeded) => DomainMeterStatus::Exceeded,
        _ => DomainMeterStatus::Unknown,
    }
}

fn parse_resets_at(raw: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(raw, &Rfc3339).ok()
}

/// Maps `pools` and publishes a non-empty snapshot. Never fails the session.
pub(crate) async fn ingest(sink: &Arc<dyn EventSink>, provider: &str, pools: Vec<QuotaPool>) {
    let Ok(provider_id) = ProviderId::new(provider) else {
        tracing::debug!(
            provider,
            "skipping quota snapshot for an invalid provider id"
        );
        return;
    };
    let Some(usage) = map_snapshot(provider_id, &pools, OffsetDateTime::now_utc()) else {
        return;
    };
    sink.account_usage(usage).await;
}

/// Spawns a `quota/status` read when the agent advertised the capability.
pub(crate) fn request_if_supported(
    supported: bool,
    cx: agent_client_protocol::v1::ConnectionTo<Agent>,
    sink: Arc<dyn EventSink>,
    provider: String,
) {
    if supported {
        request_status(cx, sink, provider);
    }
}

/// Spawns `quota/status` and returns at once. Errors and timeouts are logged and dropped.
pub(crate) fn request_status(
    cx: agent_client_protocol::v1::ConnectionTo<Agent>,
    sink: Arc<dyn EventSink>,
    provider: String,
) {
    tokio::spawn(async move {
        match tokio::time::timeout(QUOTA_REQUEST_TIMEOUT, fetch_status(&cx, &sink, &provider)).await
        {
            Ok(()) => {}
            Err(_) => {
                tracing::debug!(provider, "ACP quota/status timed out");
            }
        }
    });
}

async fn fetch_status(
    cx: &agent_client_protocol::v1::ConnectionTo<Agent>,
    sink: &Arc<dyn EventSink>,
    provider: &str,
) {
    match cx
        .send_request(QuotaStatusRequest::new())
        .block_task()
        .await
    {
        Ok(response) => ingest(sink, provider, response.pools).await,
        Err(err) => {
            tracing::debug!(error = %err, provider, "ACP quota/status failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jsonl::inbound_jsonl_msgs;
    use agent_client_protocol::v1::schema::QuotaStatusUpdateNotification;

    fn pool(id: &str, meters: Vec<QuotaMeter>) -> QuotaPool {
        QuotaPool::new(id, meters)
    }

    fn meter(id: &str) -> QuotaMeter {
        QuotaMeter::new(id)
    }

    fn mapped(pools: &[QuotaPool]) -> AccountUsage {
        map_snapshot(
            ProviderId::new("claude").expect("provider"),
            pools,
            OffsetDateTime::UNIX_EPOCH,
        )
        .expect("non-empty")
    }

    #[test]
    fn mapping_table_windows_and_monthly_cap() {
        let usage = mapped(&[pool(
            "plan",
            vec![
                meter("five_hour").window("PT5H"),
                meter("seven_day").window("P7D"),
                meter("day").window("P1D"),
                meter("monthly_cap"),
                meter("mystery").window("PT1H"),
            ],
        )
        .label("Plan usage")
        .state(QuotaPoolState::Available)]);
        let kinds: Vec<_> = usage.pools[0]
            .meters
            .iter()
            .map(|meter| meter.kind)
            .collect();
        assert_eq!(
            kinds,
            vec![
                UsageMeterKind::Window5h,
                UsageMeterKind::Weekly,
                UsageMeterKind::Daily,
                UsageMeterKind::Monthly,
                UsageMeterKind::Unknown,
            ]
        );
    }

    #[test]
    fn seven_day_opus_sets_scope() {
        let usage = mapped(&[pool(
            "seven_day_opus",
            vec![meter("seven_day").window("P7D")],
        )]);
        assert_eq!(usage.pools[0].scope.as_deref(), Some("opus"));
    }

    #[test]
    fn resets_at_without_percent_stays_unknown_usage() {
        let usage = mapped(&[pool(
            "plan",
            vec![
                meter("five_hour")
                    .window("PT5H")
                    .resets_at("2026-12-12T20:20:00.000Z"),
            ],
        )]);
        let mapped_meter = &usage.pools[0].meters[0];
        assert_eq!(mapped_meter.used_percent, None);
        assert!(mapped_meter.resets_at.is_some());
    }

    #[test]
    fn unavailable_extra_usage_pool_is_kept() {
        let usage = mapped(&[pool("extra_usage", vec![])
            .label("Extra usage")
            .description("Disabled by your organization")
            .state(QuotaPoolState::Unavailable)]);
        assert_eq!(usage.pools[0].id, "extra_usage");
        assert_eq!(usage.pools[0].state, DomainPoolState::Unavailable);
        assert_eq!(
            usage.pools[0].description.as_deref(),
            Some("Disabled by your organization")
        );
        assert_eq!(usage.pools[0].meters.len(), 0);
    }

    #[test]
    fn empty_pools_are_dropped() {
        assert!(
            map_snapshot(
                ProviderId::new("claude").expect("provider"),
                &[],
                OffsetDateTime::UNIX_EPOCH,
            )
            .is_none()
        );
    }

    #[test]
    fn recorded_claude_quota_status_update_maps() {
        let text = include_str!("../../tests/fixtures/claude/basic.jsonl");
        let params = inbound_jsonl_msgs(text)
            .find(|msg| {
                msg.get("method").and_then(|value| value.as_str()) == Some("quota/status_update")
            })
            .and_then(|msg| msg.get("params").cloned())
            .expect("quota/status_update line");
        let update: QuotaStatusUpdateNotification =
            serde_json::from_value(params).expect("quota params");
        let usage = mapped(&update.pools);
        assert_eq!(usage.provider.as_str(), "claude");
        assert!(
            usage.pools[0]
                .meters
                .iter()
                .any(|meter| meter.kind == UsageMeterKind::Window5h)
        );
        assert_eq!(
            usage
                .pools
                .iter()
                .find(|pool| pool.id == "extra_usage")
                .map(|pool| pool.state),
            Some(DomainPoolState::Unavailable)
        );
    }
}
